use std::cell::RefCell;
use std::collections::BTreeMap;

use necrosis_diags::{FileId, Span};
use necrosis_infer::Ty;
use necrosis_resolve::{SymbolId, Target};
use necrosis_syntax::{Expr, UnaryOp};

use super::{site, unsupported, Builder, Context, LowerError};

#[derive(Clone)]
pub(super) struct Instance {
    pub(super) source: SymbolId,
    pub(super) symbol: SymbolId,
    pub(super) callbacks: Vec<SymbolId>,
    pub(super) types: Substitution,
    pub(super) witness_file: Option<FileId>,
}

impl Instance {
    pub(super) fn ordinary(source: SymbolId) -> Self {
        Self {
            source,
            symbol: source,
            callbacks: Vec::new(),
            types: BTreeMap::new(),
            witness_file: None,
        }
    }
}

pub(super) type Substitution = BTreeMap<(usize, String), Ty>;
type InstanceKey = (usize, Vec<usize>);
type InstanceDetails = (Substitution, Option<FileId>, SymbolId);

/// A generic rite that leads back to itself with new types would need instances
/// without end. These limits are far above what other programs need.
const MAX_TYPE_PARTS: usize = 256;
/// For one rite with the same callbacks.
const MAX_INSTANCES: usize = 1024;

#[derive(Default)]
struct Queue {
    symbols: BTreeMap<InstanceKey, Vec<InstanceDetails>>,
    pending: Vec<Instance>,
}

pub(super) struct Specializations {
    first_symbol: usize,
    queue: RefCell<Queue>,
}

impl Specializations {
    pub(super) fn new(first_symbol: usize) -> Self {
        Self {
            first_symbol,
            queue: RefCell::default(),
        }
    }

    pub(super) fn get(&self, index: usize) -> Option<Instance> {
        self.queue.borrow().pending.get(index).cloned()
    }
}

impl Context<'_> {
    /// The instance of a rite with these callbacks and types. The first request
    /// adds it.
    pub(super) fn request_typed(
        &self,
        source: SymbolId,
        callbacks: Vec<SymbolId>,
        types: Substitution,
        witness_file: Option<FileId>,
        span: Span,
    ) -> Result<SymbolId, LowerError> {
        let mut queue = self.specializations.queue.borrow_mut();
        let key = (source.0, callbacks.iter().map(|symbol| symbol.0).collect());
        let known = queue.symbols.get(&key).map_or(&[][..], Vec::as_slice);
        if let Some((_, _, symbol)) = known
            .iter()
            .find(|(arguments, file, _)| arguments == &types && file == &witness_file)
        {
            return Ok(*symbol);
        }
        let name = &self.rites[&source.0].name;
        let mut parts = MAX_TYPE_PARTS;
        if !types.values().all(|ty| fits(ty, &mut parts)) {
            return Err(unsupported(
                span,
                format!("types of generic rite `{name}` exceed {MAX_TYPE_PARTS} parts; a rite that leads back to itself with a larger type never ends"),
            ));
        }
        if known.len() == MAX_INSTANCES {
            return Err(unsupported(
                span,
                format!("generic rite `{name}` exceeds {MAX_INSTANCES} native instances"),
            ));
        }
        let symbol = SymbolId(self.specializations.first_symbol + queue.pending.len());
        queue.pending.push(Instance {
            source,
            symbol,
            callbacks,
            types: types.clone(),
            witness_file,
        });
        queue
            .symbols
            .entry(key)
            .or_default()
            .push((types, witness_file, symbol));
        Ok(symbol)
    }

    pub(super) fn signature(
        &self,
        source: SymbolId,
        span: Span,
    ) -> Result<(&[Ty], &Ty), LowerError> {
        let signature = self.inferred.symbol(source).or_else(|| {
            let method = self.rites.get(&source.0)?;
            self.inferred.method_declaration(method.span)
        });
        let Some(Ty::Function(parameters, result)) = signature else {
            return Err(unsupported(span, "rite signature has no inferred type"));
        };
        Ok((parameters, result))
    }

    pub(super) fn specializes(&self, symbol: SymbolId, span: Span) -> Result<bool, LowerError> {
        let (parameters, _) = self.signature(symbol, span)?;
        Ok(self
            .rites
            .get(&symbol.0)
            .is_some_and(|rite| !rite.generics.is_empty())
            || parameters.iter().any(|ty| matches!(ty, Ty::Function(..))))
    }

    pub(super) fn target(&self, path: &[String], span: Span) -> Option<Target> {
        self.references.get(&site(span))?.get(path).copied()
    }
}

impl Builder<'_> {
    pub(super) fn callback(&self, name: &str, span: Span) -> Option<SymbolId> {
        self.local(name, span).err()?;
        self.callbacks.get(name).copied()
    }

    fn rite_argument(&self, expr: &Expr, span: Span) -> Result<SymbolId, LowerError> {
        let path = match expr {
            Expr::Ident(name) if self.local(name, span).is_err() => {
                if let Some(callback) = self.callback(name, span) {
                    return Ok(callback);
                }
                std::slice::from_ref(name)
            }
            Expr::Path(path) => path.as_slice(),
            _ => return Err(unsupported(span, "callback must be a known rite")),
        };
        let Some(Target::Symbol(rite)) = self.context.target(path, span) else {
            return Err(unsupported(span, "callback must be a known rite"));
        };
        if self.context.specializes(rite, span)? {
            return Err(unsupported(
                span,
                "callback must have a concrete native signature",
            ));
        }
        Ok(rite)
    }

    /// Specialize int-generic rites for statically named callbacks. The callback
    /// identities are part of the instance key and need no runtime slots.
    /// The source checker lets `&mut ~T` stand for `&mut T`, but an owned value
    /// lives in its owner's region rather than in a slot of its own.
    fn check_owner_borrows(
        &self,
        target: SymbolId,
        args: &[Expr],
        span: Span,
    ) -> Result<(), LowerError> {
        let (parameters, _) = self.context.signature(target, span)?;
        for (parameter, arg) in parameters.iter().zip(args) {
            let Some(expected) = exclusive_referent(parameter) else {
                continue;
            };
            let found = self.native_ty(arg, span)?;
            if matches!(exclusive_referent(&found), Some(Ty::Owned(_)))
                && !matches!(expected, Ty::Owned(_) | Ty::Parameter { .. })
            {
                return Err(unsupported(
                    span,
                    "a mutable reference to an owner cannot be passed as one to its value; declare the parameter as `&mut ~T`",
                ));
            }
        }
        Ok(())
    }

    pub(super) fn specialize_call<'expr>(
        &self,
        target: SymbolId,
        args: &'expr [Expr],
        result: &Ty,
        span: Span,
    ) -> Result<(SymbolId, Vec<&'expr Expr>), LowerError> {
        self.check_owner_borrows(target, args, span)?;
        if !self.context.specializes(target, span)? {
            return Ok((target, args.iter().collect()));
        }
        let (parameters, output) = self.context.signature(target, span)?;
        let mut types = BTreeMap::new();
        collect_generics(output, result, &mut types);
        let mut callbacks = Vec::new();
        let mut values = Vec::new();
        for (parameter, arg) in parameters.iter().zip(args) {
            collect_generics(parameter, &self.native_ty(arg, span)?, &mut types);
            if matches!(parameter, Ty::Function(..)) {
                callbacks.push(self.rite_argument(arg, span)?);
            } else {
                values.push(arg);
            }
        }
        let witness_file = (!types.is_empty()).then_some(self.witness_file.unwrap_or(span.file));
        let symbol = self
            .context
            .request_typed(target, callbacks, types, witness_file, span)?;
        Ok((symbol, values))
    }
}

/// The value that an exclusive reference refers to.
fn exclusive_referent(ty: &Ty) -> Option<&Ty> {
    match ty {
        Ty::Ref {
            mutable: true,
            inner,
        } => Some(inner),
        _ => None,
    }
}

/// Take the parts of a type from the ones left. Whether there were enough.
fn fits(ty: &Ty, left: &mut usize) -> bool {
    if *left == 0 {
        return false;
    }
    *left -= 1;
    ty.children().all(|child| fits(child, left))
}

pub(super) fn collect_generics(template: &Ty, actual: &Ty, types: &mut Substitution) {
    if let Ty::Parameter { owner, name } = template {
        types.insert((owner.0, name.clone()), actual.clone());
        return;
    }
    for (expected, found) in template.children().zip(actual.children()) {
        collect_generics(expected, found, types);
    }
}

impl Context<'_> {
    pub(super) fn apply_types(&self, ty: &Ty, types: &Substitution, file: FileId) -> Ty {
        if let Ty::Parameter { owner, name } = ty {
            return types
                .get(&(owner.0, name.clone()))
                .cloned()
                .unwrap_or_else(|| ty.clone());
        }
        let mapped = ty.map_children(|child| self.apply_types(child, types, file));
        if let Ty::Projection {
            graft,
            receiver,
            args,
            name,
        } = &mapped
        {
            if let Some(associated) = self
                .inferred
                .graft_witness_associated(*graft, receiver, args, file, name)
            {
                return associated.clone();
            }
        }
        mapped
    }
}

impl Builder<'_> {
    /// The type of an expression in this instance.
    ///
    /// A shared borrow of an owner is already the value that it owns, so `*` leads
    /// from it to that value and not to an owner that could be read again.
    pub(super) fn native_ty(&self, expression: &Expr, span: Span) -> Result<Ty, LowerError> {
        if let Expr::Unary(UnaryOp::Deref, inner) = expression {
            if let Ty::Ref {
                mutable: false,
                inner: shared,
            } = self.native_ty(inner, span)?
            {
                if let Ty::Owned(value) = *shared {
                    return Ok(*value);
                }
            }
        }
        self.ty(expression, span).map(|ty| {
            self.context
                .apply_types(ty, &self.types, self.witness_file.unwrap_or(span.file))
        })
    }
}
