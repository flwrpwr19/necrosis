use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;
use necrosis_infer::Ty;
use necrosis_syntax::{Arm, Expr, MatchExpr, Pattern, UnaryOp};

use super::{unsupported, Builder, LowerError};
use crate::{BlockId, InstructionKind, LocalId, Scalar, Terminator, Value};

impl Builder<'_> {
    pub(super) fn match_scalar(
        &mut self,
        node: &MatchExpr,
        result: Option<Scalar>,
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let boolean = matches!(self.native_ty(&node.scrutinee, span)?, Ty::Bool);
        let input = self.required(&node.scrutinee, span)?;
        let mut seen = BTreeSet::new();
        let mut cases = Vec::new();
        let mut arms = Vec::new();
        let mut otherwise = None;
        for arm in &node.arms {
            let key = match &arm.pattern {
                Pattern::Wildcard | Pattern::Ident(_) | Pattern::Binding(_) => None,
                Pattern::Literal(expr) => Some(literal(expr).ok_or_else(|| {
                    unsupported(
                        arm.span,
                        "native switch requires an integer or Boolean pattern",
                    )
                })?),
                _ => {
                    return Err(unsupported(
                        arm.span,
                        "pattern is outside native scalar match",
                    ))
                }
            };
            if let Some(key) = key {
                if !seen.insert(key) {
                    continue;
                }
            }
            let target = self.block();
            arms.push((target, arm));
            match key {
                Some(key) if !boolean || seen.len() < 2 => cases.push((key, target)),
                _ => {
                    otherwise = Some(target);
                    break;
                }
            }
        }
        let otherwise =
            otherwise.ok_or_else(|| unsupported(span, "scalar match needs a fallback"))?;
        self.finish(Terminator::Switch {
            input,
            cases,
            otherwise,
        });

        let output = result.map(|ty| self.slot(ty));
        let mut exits = Vec::new();
        for (target, arm) in arms {
            if let Some(exit) = self.scalar_arm(target, arm, input, output)? {
                exits.push(exit);
            }
        }
        Ok(self.match_join(output, exits, span))
    }

    pub(super) fn match_join(
        &mut self,
        output: Option<LocalId>,
        exits: Vec<BlockId>,
        span: Span,
    ) -> Option<Value> {
        self.current = match exits.as_slice() {
            [] => None,
            [exit] => Some(*exit),
            _ => {
                let join = self.block();
                for exit in exits {
                    self.blocks[exit.0].terminator = Some(Terminator::Jump(join));
                }
                Some(join)
            }
        };
        output
            .filter(|_| self.current.is_some())
            .map(|local| self.load(local, span))
    }

    fn scalar_arm(
        &mut self,
        block: BlockId,
        arm: &Arm,
        input: Value,
        output: Option<LocalId>,
    ) -> Result<Option<BlockId>, LowerError> {
        self.current = Some(block);
        self.scopes.push(BTreeMap::new());
        self.owned_scopes.push(Vec::new());
        if let Pattern::Ident(name) | Pattern::Binding(name) = &arm.pattern {
            self.bind_pattern(name, input, arm.span)?;
        }
        let value = self.expression(&arm.body, arm.span)?;
        self.scopes.pop();
        self.exit_owner_scope(value, arm.span);
        self.branch_exit(output, value, arm.span)
    }

    pub(super) fn bind_pattern(
        &mut self,
        name: &str,
        value: Value,
        span: Span,
    ) -> Result<(), LowerError> {
        let local = self.bind(name, span)?;
        self.emit(span, InstructionKind::Store { local, value });
        Ok(())
    }

    pub(super) fn pattern_literal(&mut self, expr: &Expr, span: Span) -> Result<Value, LowerError> {
        match expr {
            Expr::Str(value) => Ok(self.string(value, span)),
            Expr::Bool(value) => Ok(Value::Bool(*value)),
            Expr::Char(value) => Ok(Value::Char(*value)),
            Expr::Float(value) => Ok(Value::Float(value.to_bits())),
            Expr::Unary(UnaryOp::Neg, value) if matches!(value.as_ref(), Expr::Float(_)) => {
                self.fossil(expr, span)
            }
            _ => literal(expr).map(Value::Int).ok_or_else(|| {
                unsupported(span, "native pattern requires an int, bool, or str literal")
            }),
        }
    }

    pub(super) fn require_pattern(
        &mut self,
        condition: Value,
        matches_when_true: bool,
        otherwise: &mut Option<BlockId>,
    ) {
        let matched = self.block();
        let rejected = *otherwise.get_or_insert_with(|| self.block());
        let (yes, no) = if matches_when_true {
            (matched, rejected)
        } else {
            (rejected, matched)
        };
        self.finish(Terminator::Branch { condition, yes, no });
        self.current = Some(matched);
    }
}

fn literal(expr: &Expr) -> Option<i64> {
    match expr {
        Expr::Int(value) => Some(*value),
        Expr::Bool(value) => Some(i64::from(*value)),
        Expr::Unary(UnaryOp::Neg, value) => match value.as_ref() {
            Expr::Int(value) => value.checked_neg(),
            _ => None,
        },
        _ => None,
    }
}
