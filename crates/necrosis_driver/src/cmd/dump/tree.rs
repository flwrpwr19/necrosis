//! The syntax tree, one node per line, children indented below their parent.
//!
//! A line is `Kind [start end] [detail]`. An absent child or an empty list
//! inside a node is written as `None`, so children keep their positions.

use std::fmt::{Display, Write};

use necrosis_diags::Span;
use necrosis_infer::Inferred;
use necrosis_syntax::{
    Arm, BinOp, Block, ElementExpr, Expr, GenericParam, GraftDecl, IfExpr, ImplBlock, MatchExpr,
    Param, Pattern, RiteDecl, Spanned, Stmt, SurfaceBody, SurfaceItem, TokenDecl, Tome, TomeItem,
    Type, TypeAlias, UnaryOp, VesselDecl,
};

pub(super) fn render(tome: &Tome) -> String {
    let mut tree = Tree::default();
    for item in &tome.items {
        tree.item(item);
    }
    tree.text
}

/// The tree with what inference found after each node: ` : TYPE` for an
/// expression, ` -> FILE START END` for the rite that a method call or a loop
/// uses, and ` unreachable` for a match arm.
pub(super) fn render_typed(tome: &Tome, inferred: &Inferred) -> String {
    let mut tree = Tree {
        inferred: Some(inferred),
        ..Tree::default()
    };
    for item in &tome.items {
        tree.item(item);
    }
    tree.text
}

#[derive(Default)]
struct Tree<'a> {
    text: String,
    depth: usize,
    inferred: Option<&'a Inferred>,
    /// What inference found for the next node.
    note: String,
}

fn spanned(kind: &str, span: Span) -> String {
    format!("{kind} {} {}", span.start, span.end)
}

fn named(kind: &str, span: Span, name: &str) -> String {
    format!("{kind} {} {} {name}", span.start, span.end)
}

/// Literal text with its control characters escaped, so it fits on one line.
fn escaped(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, ch| {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            _ => out.push(ch),
        }
        out
    })
}

impl Tree<'_> {
    fn leaf(&mut self, label: impl Display) {
        let indent = self.depth * 2;
        let note = std::mem::take(&mut self.note);
        writeln!(self.text, "{:indent$}{label}{note}", "")
            .expect("writing to a string cannot fail");
    }

    fn note_expression(&mut self, expr: &Expr) {
        let Some(inferred) = self.inferred else {
            return;
        };
        if let Some(ty) = inferred.expression(expr) {
            self.note = format!(" : {ty}");
        }
        if let Some(target) = inferred.method_target(expr) {
            self.note_target(target);
        }
        if let Some((graft, arguments)) = inferred.graft_call(expr) {
            write!(self.note, " graft {}", graft.0).expect("writing to a string cannot fail");
            for argument in arguments {
                write!(self.note, " {argument}").expect("writing to a string cannot fail");
            }
        }
    }

    fn note_target(&mut self, target: Span) {
        write!(self.note, " -> {}", super::position(target))
            .expect("writing to a string cannot fail");
    }

    fn node(&mut self, label: impl Display, children: impl FnOnce(&mut Self)) {
        self.leaf(label);
        self.depth += 1;
        children(self);
        self.depth -= 1;
    }

    fn option<T>(&mut self, value: Option<&T>, write: impl FnOnce(&mut Self, &T)) {
        match value {
            Some(value) => write(self, value),
            None => self.leaf("None"),
        }
    }

    fn each<T>(&mut self, items: &[T], write: impl Fn(&mut Self, &T)) {
        for item in items {
            write(self, item);
        }
    }

    fn list<T>(&mut self, items: &[T], write: impl Fn(&mut Self, &T)) {
        if items.is_empty() {
            self.leaf("None");
        } else {
            self.node("List", |tree| tree.each(items, write));
        }
    }

    fn item(&mut self, item: &Spanned<TomeItem>) {
        match &item.node {
            TomeItem::Rite(rite) => self.rite("Rite", rite),
            TomeItem::ExternC(rite) => self.rite("ExternC", rite),
            TomeItem::Culture(rite) => {
                self.node(named("Culture", rite.span, &rite.name), |tree| {
                    tree.option(rite.body.as_ref(), Self::block);
                });
            }
            TomeItem::Tissue(tissue) => {
                self.node(named("Tissue", tissue.span, &tissue.name), |tree| {
                    tree.list(&tissue.generics, Self::generic);
                    tree.each(&tissue.fields, |tree, field| {
                        tree.node(named("Field", field.span, &field.name), |tree| {
                            tree.ty(&field.ty);
                        });
                    });
                });
            }
            TomeItem::Enum(decl) => {
                self.node(named("Enum", decl.span, &decl.name), |tree| {
                    tree.list(&decl.generics, Self::generic);
                    tree.each(&decl.variants, |tree, variant| {
                        tree.node(named("Variant", variant.span, &variant.name), |tree| {
                            tree.each(&variant.payload, Self::ty);
                        });
                    });
                });
            }
            TomeItem::DeriveCopy(ty) => {
                self.node(spanned("DeriveCopy", item.span), |tree| tree.ty(ty));
            }
            TomeItem::TypeAlias(alias) => self.alias(alias),
            TomeItem::Graft(graft) => self.graft(graft),
            TomeItem::Impl(block) => self.impl_block(block),
            TomeItem::Expose(inner) => {
                self.node(spanned("Expose", item.span), |tree| tree.item(inner));
            }
            TomeItem::GraftStmt(graft) => {
                let label = named("Import", graft.span, &graft.path.join("::"));
                self.node(label, |tree| tree.option(graft.alias.as_ref(), Self::name));
            }
            TomeItem::Fossil(fossil) => {
                self.binding(
                    "Fossil",
                    fossil.span,
                    &fossil.name,
                    &fossil.ty,
                    &fossil.value,
                );
            }
            TomeItem::Vessel(vessel) => self.vessel(vessel),
            TomeItem::Token(token) => self.token(token),
            TomeItem::Surface(surface) => {
                self.node(named("Surface", surface.span, &surface.name), |tree| {
                    tree.list(&surface.params, Self::param);
                    tree.surface_body(&surface.body);
                });
            }
        }
    }

    #[allow(clippy::ptr_arg)]
    fn name(&mut self, name: &String) {
        self.leaf(format_args!("Name {name}"));
    }

    fn rite(&mut self, kind: &str, rite: &RiteDecl) {
        self.node(named(kind, rite.span, &rite.name), |tree| {
            tree.list(&rite.generics, Self::generic);
            tree.list(&rite.params, Self::param);
            tree.option(rite.ret.as_ref(), Self::ty);
            tree.option(rite.body.as_ref(), Self::block);
        });
    }

    fn alias(&mut self, alias: &TypeAlias) {
        self.node(named("TypeAlias", alias.span, &alias.name), |tree| {
            tree.list(&alias.generics, Self::generic);
            tree.ty(&alias.ty);
        });
    }

    fn graft(&mut self, graft: &GraftDecl) {
        self.node(named("Graft", graft.span, &graft.name), |tree| {
            tree.list(&graft.generics, Self::generic);
            tree.list(&graft.associated_types, Self::name);
            tree.each(&graft.items, |tree, item| {
                tree.node(named("GraftRite", item.span, &item.name), |tree| {
                    tree.list(&item.params, Self::param);
                    tree.option(item.ret.as_ref(), Self::ty);
                });
            });
        });
    }

    fn impl_block(&mut self, block: &ImplBlock) {
        self.node(spanned("Impl", block.span), |tree| {
            tree.list(&block.generics, Self::generic);
            tree.option(block.graft.as_ref(), Self::ty);
            tree.ty(&block.ty);
            tree.list(&block.associated_types, Self::alias);
            tree.each(&block.rites, |tree, rite| tree.rite("Rite", rite));
        });
    }

    fn binding(&mut self, kind: &str, span: Span, name: &str, ty: &Type, value: &Expr) {
        self.node(named(kind, span, name), |tree| {
            tree.ty(ty);
            tree.expr(value);
        });
    }

    fn vessel(&mut self, vessel: &VesselDecl) {
        let kind = if vessel.mutable {
            "MutVessel"
        } else {
            "Vessel"
        };
        self.node(named(kind, vessel.span, &vessel.name), |tree| {
            tree.option(vessel.ty.as_ref(), Self::ty);
            tree.option(vessel.init.as_ref(), Self::expr);
        });
    }

    fn token(&mut self, token: &TokenDecl) {
        self.node(named("Token", token.span, &token.path.join(".")), |tree| {
            tree.ty(&token.ty);
            tree.expr(&token.value);
            tree.each(&token.variants, |tree, variant| {
                tree.node(named("TokenVariant", variant.span, &variant.name), |tree| {
                    tree.expr(&variant.value);
                });
            });
        });
    }

    fn generic(&mut self, param: &GenericParam) {
        self.node(format_args!("Generic {}", param.name), |tree| {
            tree.option(param.bound.as_ref(), Self::ty);
        });
    }

    fn param(&mut self, param: &Param) {
        self.node(named("Param", param.span, &param.name), |tree| {
            tree.ty(&param.ty);
        });
    }

    fn surface_body(&mut self, body: &SurfaceBody) {
        self.node(spanned("SurfaceBody", body.span), |tree| {
            tree.each(&body.items, |tree, item| tree.surface_item(&item.node));
        });
    }

    fn surface_item(&mut self, item: &SurfaceItem) {
        match item {
            SurfaceItem::Property(property) => {
                let label = named("Property", property.span, &property.path.join("."));
                self.node(label, |tree| tree.expr(&property.value));
            }
            SurfaceItem::Element(element) => self.element(element),
            SurfaceItem::Derived(derived) => {
                self.binding(
                    "Derived",
                    derived.span,
                    &derived.name,
                    &derived.ty,
                    &derived.value,
                );
            }
            SurfaceItem::Vessel(vessel) => self.vessel(vessel),
            SurfaceItem::Ambient(ambient) => {
                self.node(named("Ambient", ambient.span, &ambient.name), |tree| {
                    tree.ty(&ambient.ty);
                    tree.expr(&ambient.value);
                    tree.surface_body(&ambient.body);
                });
            }
            SurfaceItem::When(when) => self.node(spanned("When", when.span), |tree| {
                tree.expr(&when.condition);
                tree.surface_body(&when.body);
            }),
        }
    }

    fn element(&mut self, element: &ElementExpr) {
        self.node(named("Element", element.span, &element.name), |tree| {
            tree.list(&element.args, Self::expr);
            tree.option(element.style.as_ref(), |tree, path| {
                tree.leaf(format_args!("Style {}", path.join(".")));
            });
            tree.option(element.body.as_ref(), Self::surface_body);
        });
    }

    fn block(&mut self, block: &Block) {
        self.node(spanned("Block", block.span), |tree| {
            tree.option(block.tail.as_deref(), |tree, tail| {
                tree.node(spanned("Tail", tail.span), |tree| tree.expr(&tail.node));
            });
            tree.each(&block.stmts, Self::stmt);
        });
    }

    fn stmt(&mut self, stmt: &Spanned<Stmt>) {
        let span = stmt.span;
        match &stmt.node {
            Stmt::Let(vessel) => self.vessel(vessel),
            Stmt::Unpack(unpack) => {
                let kind = if unpack.mutable {
                    "MutUnpack"
                } else {
                    "Unpack"
                };
                self.node(spanned(kind, unpack.span), |tree| {
                    tree.pattern(&unpack.pattern);
                    tree.option(unpack.ty.as_ref(), Self::ty);
                    tree.expr(&unpack.init);
                });
            }
            Stmt::Fossil(fossil) => {
                self.binding(
                    "Fossil",
                    fossil.span,
                    &fossil.name,
                    &fossil.ty,
                    &fossil.value,
                );
            }
            Stmt::Return(value) => self.node(spanned("Return", span), |tree| {
                tree.option(value.as_ref(), Self::expr);
            }),
            Stmt::Break(value) => self.node(spanned("Break", span), |tree| {
                tree.option(value.as_ref(), Self::expr);
            }),
            Stmt::Continue => self.leaf(spanned("Continue", span)),
            Stmt::While(stmt) => self.node(spanned("While", span), |tree| {
                tree.expr(&stmt.condition);
                tree.block(&stmt.body);
            }),
            Stmt::For(stmt) => {
                if let Some(target) = self
                    .inferred
                    .and_then(|inferred| inferred.iterator_target(span))
                {
                    self.note_target(target);
                }
                self.node(named("For", span, &stmt.binding), |tree| {
                    tree.expr(&stmt.iterable);
                    tree.block(&stmt.body);
                });
            }
            Stmt::If(value) => self.node(spanned("Control", span), |tree| tree.if_expr(value)),
            Stmt::Match(value) => {
                self.node(spanned("Control", span), |tree| tree.match_expr(value));
            }
            Stmt::Expr(value) => self.node(spanned("Expression", span), |tree| tree.expr(value)),
        }
    }

    fn if_expr(&mut self, value: &IfExpr) {
        self.node("If", |tree| {
            tree.expr(&value.condition);
            tree.block(&value.then_block);
            tree.option(value.else_branch.as_deref(), Self::expr);
        });
    }

    fn match_expr(&mut self, value: &MatchExpr) {
        self.node("Match", |tree| {
            tree.expr(&value.scrutinee);
            tree.each(&value.arms, |tree, arm: &Arm| {
                if tree
                    .inferred
                    .is_some_and(|inferred| inferred.unreachable_match_arm(arm.span))
                {
                    tree.note = " unreachable".into();
                }
                tree.node(spanned("Arm", arm.span), |tree| {
                    tree.pattern(&arm.pattern);
                    tree.expr(&arm.body);
                });
            });
        });
    }

    fn pattern(&mut self, pattern: &Pattern) {
        match pattern {
            Pattern::Ident(name) => self.leaf(format_args!("IdentPattern {name}")),
            Pattern::Binding(name) => self.leaf(format_args!("Binding {name}")),
            Pattern::Wildcard => self.leaf("Wildcard"),
            Pattern::Literal(value) => self.node("LiteralPattern", |tree| tree.expr(value)),
            Pattern::Tuple(items) => {
                self.node("TuplePattern", |tree| tree.each(items, Self::pattern));
            }
            Pattern::Variant(path, items) => {
                self.node(format_args!("VariantPattern {}", path.join("::")), |tree| {
                    tree.each(items, Self::pattern);
                });
            }
            Pattern::Struct(path, fields) => {
                self.node(format_args!("StructPattern {}", path.join("::")), |tree| {
                    tree.each(fields, |tree, (name, value)| {
                        tree.node(format_args!("FieldPattern {name}"), |tree| {
                            tree.pattern(value);
                        });
                    });
                });
            }
        }
    }

    fn exprs(&mut self, label: impl Display, first: &[&Expr], rest: &[Expr]) {
        self.node(label, |tree| {
            tree.each(first, |tree, value| tree.expr(value));
            tree.each(rest, Self::expr);
        });
    }

    fn fields(&mut self, label: impl Display, fields: &[(String, Expr)]) {
        self.node(label, |tree| {
            tree.each(fields, |tree, (name, value)| {
                tree.exprs(format_args!("FieldValue {name}"), &[value], &[]);
            });
        });
    }

    fn expr(&mut self, expr: &Expr) {
        self.note_expression(expr);
        match expr {
            Expr::Int(value) => self.leaf(format_args!("Int {value}")),
            Expr::Float(value) => self.leaf(format_args!("Float {value}")),
            Expr::Str(value) => self.leaf(format_args!("Str {}", escaped(value))),
            Expr::Char(value) => {
                self.leaf(format_args!(
                    "Char {}",
                    escaped(value.encode_utf8(&mut [0; 4]))
                ));
            }
            Expr::Bool(value) => self.leaf(format_args!("Bool {value}")),
            Expr::Color(value) => self.leaf(format_args!("Color {value}")),
            Expr::Length(value, unit) => self.leaf(format_args!("Length {value}{unit}")),
            Expr::Duration(value, unit) => self.leaf(format_args!("Duration {value}{unit}")),
            Expr::Ident(name) => self.leaf(format_args!("Ident {name}")),
            Expr::Path(path) => self.leaf(format_args!("Path {}", path.join("::"))),
            Expr::Binary(op, left, right) => self.exprs(
                format_args!("Binary {}", binary_spelling(*op)),
                &[left, right],
                &[],
            ),
            Expr::Unary(UnaryOp::RefMut, value) => self.exprs("MutBorrow", &[value], &[]),
            Expr::Unary(op, value) => {
                self.exprs(format_args!("Unary {}", unary_spelling(*op)), &[value], &[]);
            }
            Expr::Call(callee, args) => self.exprs("Call", &[callee], args),
            Expr::Index(value, index) => self.exprs("Index", &[value, index], &[]),
            Expr::Field(value, name) => {
                self.exprs(format_args!("FieldAccess {name}"), &[value], &[]);
            }
            Expr::Method(value, name, args) => {
                self.exprs(format_args!("Method {name}"), &[value], args);
            }
            Expr::Try(value) => self.exprs("Try", &[value], &[]),
            Expr::Array(items) => self.exprs("Array", &[], items),
            Expr::Struct(name, fields) => self.fields(format_args!("Struct {name}"), fields),
            Expr::Record(fields) => self.fields("Record", fields),
            Expr::Match(value) => self.match_expr(value),
            Expr::If(value) => self.if_expr(value),
            Expr::Block(block) => self.block(block),
            Expr::Tuple(items) => self.exprs("Tuple", &[], items),
            Expr::Range(start, end, inclusive) => {
                let kind = if *inclusive {
                    "RangeInclusive"
                } else {
                    "Range"
                };
                self.exprs(kind, &[start, end], &[]);
            }
            Expr::Closure(params, body) => self.node("Closure", |tree| {
                tree.list(params, Self::param);
                tree.block(body);
            }),
            Expr::NamedArgument(name, value) => {
                self.exprs(format_args!("NamedArgument {name}"), &[value], &[]);
            }
            Expr::Return(value) => self.exprs("ReturnValue", &[value], &[]),
            Expr::Underscore => self.leaf("Underscore"),
        }
    }

    fn ty(&mut self, ty: &Type) {
        match ty {
            Type::Named { path, args } => {
                self.node(format_args!("Named {}", path.join("::")), |tree| {
                    tree.each(args, Self::ty);
                });
            }
            Type::Ref { mutable, inner } => {
                let kind = if *mutable { "MutRef" } else { "Ref" };
                self.node(kind, |tree| tree.ty(inner));
            }
            Type::RegionRef {
                lifetime,
                mutable,
                inner,
            } => {
                let kind = if *mutable {
                    "MutRegionRef"
                } else {
                    "RegionRef"
                };
                self.node(format_args!("{kind} '{lifetime}"), |tree| tree.ty(inner));
            }
            Type::Owned(inner) => self.node("Owned", |tree| tree.ty(inner)),
            Type::Slice(inner) => self.node("Slice", |tree| tree.ty(inner)),
            Type::Array(inner, size) => self.node("ArrayType", |tree| {
                tree.ty(inner);
                tree.option(size.as_deref(), Self::expr);
            }),
            Type::Fn { params, ret } => self.node("Fn", |tree| {
                tree.option(ret.as_deref(), Self::ty);
                tree.each(params, Self::ty);
            }),
            Type::Tuple(items) => self.node("TupleType", |tree| tree.each(items, Self::ty)),
            Type::Unit => self.leaf("Unit"),
        }
    }
}

fn binary_spelling(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Concat => "++",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::Eq => "==",
        BinOp::Neq => "!=",
        BinOp::Lt => "<",
        BinOp::Gt => ">",
        BinOp::Le => "<=",
        BinOp::Ge => ">=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::Assign => "=",
    }
}

fn unary_spelling(op: UnaryOp) -> &'static str {
    match op {
        UnaryOp::Not => "!",
        UnaryOp::Neg => "-",
        UnaryOp::Ref => "&",
        UnaryOp::RefMut => "&mut",
        UnaryOp::Owned => "~",
        UnaryOp::Deref => "*",
    }
}
