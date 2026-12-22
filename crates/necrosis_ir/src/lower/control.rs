use std::collections::BTreeMap;

use necrosis_diags::Span;
use necrosis_syntax::{Expr, ForStmt, IfExpr, Stmt, WhileStmt};

use super::{unsupported, Builder, LowerError};
use crate::{Binary, BlockId, InstructionKind, LocalId, Scalar, Terminator, Value};

pub(super) struct LoopTargets {
    pub(super) exit: BlockId,
    pub(super) next: Option<BlockId>,
    owner_depth: usize,
}

impl Builder<'_> {
    pub(super) fn push_loop(&mut self, exit: BlockId, next: Option<BlockId>) {
        self.loops.push(LoopTargets {
            exit,
            next,
            owner_depth: self.owned_scopes.len(),
        });
    }

    pub(super) fn short_circuit(
        &mut self,
        required_truth: bool,
        left: &Expr,
        right: &Expr,
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let left = self.expression(left, span)?;
        if self.current.is_none() {
            return Ok(None);
        }
        let condition = left.ok_or_else(|| unsupported(span, "logical operand has no value"))?;
        let result = self.slot(Scalar::Bool);
        let rhs = self.block();
        let skip = self.block();
        let join = self.block();
        let (yes, no) = if required_truth {
            (rhs, skip)
        } else {
            (skip, rhs)
        };
        self.finish(Terminator::Branch { condition, yes, no });

        self.current = Some(skip);
        self.emit(
            span,
            InstructionKind::Store {
                local: result,
                value: Value::Bool(!required_truth),
            },
        );
        self.finish(Terminator::Jump(join));

        self.current = Some(rhs);
        let value = self.expression(right, span)?;
        if let Some(end) = self.branch_exit(Some(result), value, span)? {
            self.blocks[end.0].terminator = Some(Terminator::Jump(join));
        }

        self.current = Some(join);
        Ok(Some(self.load(result, span)))
    }

    pub(super) fn statement(&mut self, stmt: &Stmt, span: Span) -> Result<(), LowerError> {
        match stmt {
            Stmt::Let(decl) => {
                let init = decl.init.as_ref().ok_or_else(|| {
                    unsupported(span, "uninitialized vessel is outside scalar MIR")
                })?;
                let value = self.required(init, decl.span)?;
                let local = self.bind(&decl.name, decl.span)?;
                self.emit(span, InstructionKind::Store { local, value });
            }
            Stmt::Unpack(decl) => {
                let ty = self.native_ty(&decl.init, decl.span)?;
                let value = self.required(&decl.init, decl.span)?;
                self.payload_pattern(&decl.pattern, &ty, value, &mut None, decl.span)?;
            }
            Stmt::Return(value) => {
                let result = match value {
                    Some(expr) => self.expression(expr, span)?,
                    None => None,
                };
                if self.current.is_some() {
                    self.finish(Terminator::Return(result));
                }
            }
            Stmt::If(node) => {
                self.conditional(node, span, None)?;
            }
            Stmt::For(node) => self.range_loop(node, span)?,
            Stmt::While(node) => self.while_loop(node, span)?,
            Stmt::Break(None) => {
                let target = self
                    .loops
                    .last()
                    .ok_or_else(|| unsupported(span, "break requires an enclosing loop"))?;
                let (exit, depth) = (target.exit, target.owner_depth);
                self.drop_loop_owners(depth, span);
                self.finish(Terminator::Jump(exit));
            }
            Stmt::Continue => self.continue_loop(span)?,
            Stmt::Match(node) => {
                self.match_value(node, None, span)?;
            }
            Stmt::Expr(expr) => {
                self.expression(expr, span)?;
            }
            _ => return Err(unsupported(span, "statement is outside scalar MIR")),
        }
        Ok(())
    }

    fn continue_loop(&mut self, span: Span) -> Result<(), LowerError> {
        let targets = self
            .loops
            .last()
            .ok_or_else(|| unsupported(span, "continue requires an enclosing loop"))?;
        let depth = targets.owner_depth;
        // A for-loop only needs a separate step block if an arm continues.
        let next = if let Some(next) = targets.next {
            next
        } else {
            let next = self.block();
            self.loops.last_mut().expect("enclosing loop").next = Some(next);
            next
        };
        self.drop_loop_owners(depth, span);
        self.finish(Terminator::Jump(next));
        Ok(())
    }

    fn while_loop(&mut self, node: &WhileStmt, span: Span) -> Result<(), LowerError> {
        let test = self.block();
        self.finish(Terminator::Jump(test));
        self.current = Some(test);
        let condition = self.expression(&node.condition, span)?;
        if self.current.is_none() {
            return Ok(());
        }
        let condition =
            condition.ok_or_else(|| unsupported(span, "while condition has no value"))?;
        let body = self.block();
        let exit = self.block();
        self.finish(Terminator::Branch {
            condition,
            yes: body,
            no: exit,
        });
        self.current = Some(body);
        self.push_loop(exit, Some(test));
        self.body(&node.body)?;
        self.loops.pop();
        if self.current.is_some() {
            self.finish(Terminator::Jump(test));
        }
        self.current = Some(exit);
        Ok(())
    }

    pub(super) fn finish_for(&mut self, cursor: LocalId, test: BlockId, span: Span) {
        let targets = self.loops.pop().expect("for loop targets");
        if let Some(step) = targets.next {
            if self.current.is_some() {
                self.finish(Terminator::Jump(step));
            }
            self.current = Some(step);
        }
        if self.current.is_some() {
            // The range or collection test proved the cursor is below its end.
            let position = self.load(cursor, span);
            let value = self.binary(Binary::Add, Scalar::Int, position, Value::Int(1), span);
            self.emit(
                span,
                InstructionKind::Store {
                    local: cursor,
                    value,
                },
            );
            self.finish(Terminator::Jump(test));
        }
        self.current = Some(targets.exit);
    }

    pub(super) fn conditional(
        &mut self,
        node: &IfExpr,
        span: Span,
        result_type: Option<Scalar>,
    ) -> Result<Option<Value>, LowerError> {
        let condition = self.required(&node.condition, span)?;
        let result = result_type.map(|ty| self.slot(ty));
        let yes = self.block();
        let no = self.block();
        self.finish(Terminator::Branch { condition, yes, no });

        self.current = Some(yes);
        let value = self.body(&node.then_block)?;
        let yes_end = self.branch_exit(result, value, span)?;

        self.current = Some(no);
        let value = match node.else_branch.as_deref() {
            Some(Expr::If(child)) => self.conditional(child, span, result_type)?,
            Some(otherwise) => self.expression(otherwise, span)?,
            None => None,
        };
        let no_end = self.branch_exit(result, value, span)?;

        self.current = match (yes_end, no_end) {
            (Some(yes_end), Some(no_end)) => {
                let join = self.block();
                self.blocks[yes_end.0].terminator = Some(Terminator::Jump(join));
                self.blocks[no_end.0].terminator = Some(Terminator::Jump(join));
                Some(join)
            }
            (one, None) | (None, one) => one,
        };
        Ok(result
            .filter(|_| self.current.is_some())
            .map(|local| self.load(local, span)))
    }

    pub(super) fn branch_exit(
        &mut self,
        result: Option<LocalId>,
        value: Option<Value>,
        span: Span,
    ) -> Result<Option<crate::BlockId>, LowerError> {
        if self.current.is_some() {
            if let Some(local) = result {
                let value =
                    value.ok_or_else(|| unsupported(span, "branch is missing its scalar value"))?;
                self.emit(span, InstructionKind::Store { local, value });
            }
        }
        Ok(self.current.take())
    }

    fn range_loop(&mut self, node: &ForStmt, span: Span) -> Result<(), LowerError> {
        if let Some(method) = self.context.inferred.iterator_target(span) {
            return self.iterator_loop(node, method, span);
        }
        if !matches!(node.iterable, Expr::Range(..)) {
            return self.collection_loop(node, span);
        }
        let Expr::Range(start, end, false) = &node.iterable else {
            return Err(unsupported(
                span,
                "scalar MIR requires a half-open integer range",
            ));
        };
        let start = self.required(start, span)?;
        let end = self.required(end, span)?;
        self.scopes.push(BTreeMap::new());
        let local = self.bind(&node.binding, node.body.span)?;
        self.emit(
            span,
            InstructionKind::Store {
                local,
                value: start,
            },
        );
        let test = self.block();
        let body = self.block();
        let exit = self.block();
        self.finish(Terminator::Jump(test));

        self.current = Some(test);
        let value = self.load(local, span);
        let condition = self.binary(Binary::Lt, Scalar::Bool, value, end, span);
        self.finish(Terminator::Branch {
            condition,
            yes: body,
            no: exit,
        });

        self.current = Some(body);
        self.push_loop(exit, None);
        self.body(&node.body)?;
        self.finish_for(local, test, span);
        self.scopes.pop();
        Ok(())
    }
}
