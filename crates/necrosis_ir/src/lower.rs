//! Lowering from the original verified AST.

mod borrows;
mod collections;
mod control;
mod enums;
mod expressions;
mod format;
mod fossils;
mod matches;
mod methods;
mod owners;
mod records;
mod results;
mod specializations;
mod variants;

use std::collections::{BTreeMap, BTreeSet};

use necrosis_check::VerifiedProgram;
use necrosis_diags::Span;
use necrosis_infer::{Inferred, Ty};
use necrosis_resolve::{query::SymbolKind, SymbolId, Target};
use necrosis_syntax::{Block as AstBlock, FossilDecl, RiteDecl, TomeItem};

use self::specializations::{Instance, Specializations};
use crate::{
    Block, BlockId, Function, Instruction, InstructionKind, LocalId, LowerError, Program, Scalar,
    TempId, Terminator, Value,
};

type Site = (u32, u32, u32);

fn site(span: Span) -> Site {
    (span.file.0, span.start, span.end)
}

fn unsupported(span: Span, message: impl Into<String>) -> LowerError {
    LowerError {
        span,
        message: message.into(),
    }
}

/// Lower the native subset of a verified project.
///
/// # Errors
///
/// Returns the source location of the first unsupported construct.
pub fn lower(program: &VerifiedProgram) -> Result<Program, LowerError> {
    let resolved = program.resolved();
    let declarations: BTreeMap<_, _> = resolved
        .definitions
        .iter()
        .enumerate()
        .filter(|(_, def)| matches!(def.kind, Some(SymbolKind::Rite | SymbolKind::Culture)))
        .map(|(id, def)| ((site(def.span), def.name.as_str()), SymbolId(id)))
        .collect();
    let mut references = BTreeMap::<_, BTreeMap<_, _>>::new();
    let mut used_bundled_rites = BTreeSet::new();
    for reference in &resolved.references {
        if let Target::Symbol(symbol) = reference.target {
            if resolved.is_bundled_std(resolved.definitions[symbol.0].span.file) {
                used_bundled_rites.insert(symbol.0);
            }
        }
        references
            .entry(site(reference.span))
            .or_default()
            .entry(reference.path.as_slice())
            .or_insert(reference.target);
    }
    let mut rites = BTreeMap::new();
    let mut methods = BTreeMap::new();
    let mut fossils = BTreeMap::new();
    let mut roots = Vec::new();
    for (file, source) in &resolved.tomes {
        for item in &source.tome.items {
            let mut node = &item.node;
            while let TomeItem::Expose(inner) = node {
                node = &inner.node;
            }
            match node {
                TomeItem::Rite(rite) | TomeItem::Culture(rite) | TomeItem::ExternC(rite) => {
                    let symbol = *declarations
                        .get(&(site(item.span), rite.name.as_str()))
                        .ok_or_else(|| unsupported(item.span, "rite has no resolved symbol"))?;
                    rites.insert(symbol.0, rite);
                    if !resolved.is_bundled_std(*file) || used_bundled_rites.contains(&symbol.0) {
                        roots.push(symbol);
                    }
                }
                TomeItem::GraftStmt(_)
                | TomeItem::Graft(_)
                | TomeItem::TypeAlias(_)
                | TomeItem::Token(_)
                | TomeItem::Tissue(_)
                | TomeItem::Enum(_)
                | TomeItem::DeriveCopy(_) => {}
                TomeItem::Impl(block) => {
                    for method in &block.rites {
                        let symbol = SymbolId(resolved.definitions.len() + methods.len());
                        methods.insert(site(method.span), symbol);
                        rites.insert(symbol.0, method);
                    }
                }
                TomeItem::Fossil(fossil) => {
                    fossils.insert((site(item.span), fossil.name.as_str()), fossil);
                }
                _ => return Err(unsupported(item.span, "declaration is outside scalar MIR")),
            }
        }
    }
    let context = Context {
        inferred: program.inferred(),
        references,
        rites,
        specializations: Specializations::new(resolved.definitions.len() + methods.len()),
        methods,
        fossils: resolved
            .definitions
            .iter()
            .enumerate()
            .filter_map(|(id, def)| {
                fossils
                    .get(&(site(def.span), def.name.as_str()))
                    .map(|fossil| (id, *fossil))
            })
            .collect(),
    };
    let mut functions = Vec::new();
    for symbol in roots {
        let rite = context.rites[&symbol.0];
        if !context.specializes(symbol, rite.span)? {
            functions.push(Builder::lower(&context, Instance::ordinary(symbol), rite)?);
        }
    }
    let mut next = 0;
    while let Some(instance) = context.specializations.get(next) {
        let rite = context.rites[&instance.source.0];
        functions.push(Builder::lower(&context, instance, rite)?);
        next += 1;
    }
    Ok(Program { functions })
}

struct Context<'a> {
    inferred: &'a Inferred,
    references: BTreeMap<Site, BTreeMap<&'a [String], Target>>,
    rites: BTreeMap<usize, &'a RiteDecl>,
    methods: BTreeMap<Site, SymbolId>,
    fossils: BTreeMap<usize, &'a FossilDecl>,
    specializations: Specializations,
}

#[derive(Default)]
struct PendingBlock {
    instructions: Vec<Instruction>,
    terminator: Option<Terminator>,
}

struct Builder<'a> {
    context: &'a Context<'a>,
    current: Option<BlockId>,
    blocks: Vec<PendingBlock>,
    locals: Vec<Scalar>,
    temporaries: Vec<Scalar>,
    scopes: Vec<BTreeMap<String, LocalId>>,
    owned_scopes: Vec<Vec<crate::OwnerSlot>>,
    local_types: BTreeMap<usize, &'a Ty>,
    callbacks: BTreeMap<String, SymbolId>,
    types: specializations::Substitution,
    witness_file: Option<necrosis_diags::FileId>,
    loops: Vec<control::LoopTargets>,
}

impl<'a> Builder<'a> {
    fn lower(
        context: &'a Context<'a>,
        instance: Instance,
        rite: &RiteDecl,
    ) -> Result<Function, LowerError> {
        let (_, result) = context.signature(instance.source, rite.span)?;
        let result = context.apply_types(
            result,
            &instance.types,
            instance.witness_file.unwrap_or(rite.span.file),
        );
        let return_type = context.optional_scalar(&result, rite.span)?;
        let mut builder = Self {
            context,
            current: Some(BlockId(0)),
            blocks: vec![PendingBlock::default()],
            locals: Vec::new(),
            temporaries: Vec::new(),
            scopes: vec![BTreeMap::new()],
            owned_scopes: vec![Vec::new()],
            local_types: BTreeMap::new(),
            callbacks: BTreeMap::new(),
            types: instance.types,
            witness_file: instance.witness_file,
            loops: Vec::new(),
        };
        let mut callbacks = instance.callbacks.into_iter();
        let mut parameters = 0;
        for param in &rite.params {
            let Some(ty) = context.inferred.local(&param.name, param.span) else {
                return Err(unsupported(param.span, "parameter has no inferred type"));
            };
            if matches!(ty, Ty::Function(..)) {
                let target = callbacks
                    .next()
                    .ok_or_else(|| unsupported(param.span, "callback must be a known rite"))?;
                builder.callbacks.insert(param.name.clone(), target);
            } else {
                builder.bind(&param.name, param.span)?;
                parameters += 1;
            }
        }
        if let Some(body) = &rite.body {
            let result = builder.body(body)?;
            if builder.current.is_some() {
                builder.finish(Terminator::Return(result));
            }
        } else {
            builder.finish(Terminator::Extern);
        }
        let blocks = builder
            .blocks
            .into_iter()
            .map(|block| {
                Ok(Block {
                    instructions: block.instructions,
                    terminator: block
                        .terminator
                        .ok_or_else(|| unsupported(rite.span, "MIR block has no terminator"))?,
                })
            })
            .collect::<Result<_, LowerError>>()?;
        Ok(Function {
            name: rite.name.clone(),
            c_export: false,
            symbol: instance.symbol,
            span: rite.span,
            parameters,
            return_type,
            locals: builder.locals,
            temporaries: builder.temporaries,
            blocks,
        })
    }

    fn body(&mut self, body: &AstBlock) -> Result<Option<Value>, LowerError> {
        self.scopes.push(BTreeMap::new());
        self.owned_scopes.push(Vec::new());
        for statement in &body.stmts {
            if self.current.is_none() {
                break;
            }
            self.statement(&statement.node, statement.span)?;
        }
        let value = match (self.current, &body.tail) {
            (Some(_), Some(tail)) => self.expression(&tail.node, tail.span)?,
            _ => None,
        };
        self.scopes.pop();
        self.exit_owner_scope(value, body.span);
        Ok(value)
    }

    fn block(&mut self) -> BlockId {
        let id = BlockId(self.blocks.len());
        self.blocks.push(PendingBlock::default());
        id
    }

    fn finish(&mut self, terminator: Terminator) {
        let current = self
            .current
            .take()
            .expect("terminator requires an active block");
        self.blocks[current.0].terminator = Some(terminator);
    }

    fn emit(&mut self, span: Span, kind: InstructionKind) {
        let current = self.current.expect("instruction requires an active block");
        self.blocks[current.0]
            .instructions
            .push(Instruction { span, kind });
    }

    fn temp(&mut self, ty: Scalar) -> TempId {
        let id = TempId(self.temporaries.len());
        self.temporaries.push(ty);
        self.track_owner(ty, crate::OwnerSlot::Temp(id));
        id
    }

    fn bind(&mut self, name: &str, span: Span) -> Result<LocalId, LowerError> {
        let ty = self
            .context
            .inferred
            .local(name, span)
            .ok_or_else(|| unsupported(span, "local has no inferred type"))?;
        let native =
            self.context
                .apply_types(ty, &self.types, self.witness_file.unwrap_or(span.file));
        let tissue = self.context.value_tissue(&native, span)?;
        let id = self.slot(tissue);
        self.local_types.insert(id.0, ty);
        self.scopes
            .last_mut()
            .expect("local scope")
            .insert(name.into(), id);
        Ok(id)
    }

    fn slot(&mut self, ty: Scalar) -> LocalId {
        let id = LocalId(self.locals.len());
        self.locals.push(ty);
        self.track_owner(ty, crate::OwnerSlot::Local(id));
        id
    }

    fn local(&self, name: &str, span: Span) -> Result<LocalId, LowerError> {
        self.scopes
            .iter()
            .rev()
            .find_map(|frame| frame.get(name))
            .copied()
            .ok_or_else(|| unsupported(span, format!("value `{name}` is outside scalar MIR")))
    }

    fn load(&mut self, local: LocalId, span: Span) -> Value {
        let ty = self.locals[local.0];
        let out = self.temp(ty);
        let kind = if ty.owned_value().is_some() {
            InstructionKind::TakeOwned { out, local }
        } else {
            InstructionKind::Load { out, local }
        };
        self.emit(span, kind);
        Value::Temp(out)
    }

    fn binary(
        &mut self,
        op: crate::Binary,
        result: Scalar,
        left: Value,
        right: Value,
        span: Span,
    ) -> Value {
        let out = self.temp(result);
        self.emit(
            span,
            InstructionKind::Binary {
                out,
                op,
                left,
                right,
            },
        );
        Value::Temp(out)
    }
}

fn scalar(ty: &Ty, span: Span) -> Result<Scalar, LowerError> {
    match ty {
        // `void` has one value. Where a value is needed, it is a zero.
        Ty::Int | Ty::Void | Ty::Parameter { .. } => Ok(Scalar::Int),
        Ty::Float => Ok(Scalar::Float),
        Ty::Char => Ok(Scalar::Char),
        Ty::Bool => Ok(Scalar::Bool),
        Ty::Str => Ok(Scalar::Str),
        Ty::Owned(inner) => scalar(inner, span)?
            .owned()
            .ok_or_else(|| unsupported(span, format!("owned tissue `{ty}` is outside native MIR"))),
        Ty::Result(_, _) => Ok(Scalar::Result),
        Ty::Option(item)
            if matches!(item.as_ref(), Ty::Var(_)) || payload_tissue(item, span).is_ok() =>
        {
            Ok(Scalar::Option)
        }
        Ty::Map(key, item)
            if !matches!(key.as_ref(), Ty::Ref { .. })
                && !matches!(item.as_ref(), Ty::Ref { .. }) =>
        {
            Scalar::map(scalar(key, span)?, scalar(item, span)?).ok_or_else(|| {
                unsupported(span, format!("map tissue `{ty}` is outside native MIR"))
            })
        }
        Ty::Set(item) if !matches!(item.as_ref(), Ty::Ref { .. }) => {
            Scalar::set(scalar(item, span)?).ok_or_else(|| {
                unsupported(span, format!("set tissue `{ty}` is outside native MIR"))
            })
        }
        Ty::Queue(item) if !matches!(item.as_ref(), Ty::Ref { .. }) => {
            Scalar::queue(scalar(item, span)?).ok_or_else(|| {
                unsupported(span, format!("queue tissue `{ty}` is outside native MIR"))
            })
        }
        Ty::Array(item, _) if records::mutable_field(item) => {
            scalar(item, span)?;
            Ok(Scalar::LocalRecord)
        }
        Ty::Array(item, _) | Ty::Slice(item) | Ty::Vec(item) => vector_tissue(ty, item, span),
        Ty::Named(..) => Ok(Scalar::Record),
        Ty::Ref {
            mutable: true,
            inner,
        } => scalar(inner, span)?.mutable_reference().ok_or_else(|| {
            unsupported(
                span,
                format!("mutable reference tissue `{ty}` is outside native MIR"),
            )
        }),
        Ty::Tuple(items) => records::tuple_tissue(items, span),
        Ty::Ref {
            mutable: false,
            inner,
        } => match scalar(inner, span)? {
            value @ (Scalar::Int
            | Scalar::Float
            | Scalar::Char
            | Scalar::Handle
            | Scalar::StrVec
            | Scalar::Vector(_)
            | Scalar::Map
            | Scalar::TypedMap(..)
            | Scalar::Set
            | Scalar::TypedSet(_)
            | Scalar::Queue
            | Scalar::TypedQueue(_)
            | Scalar::Record
            | Scalar::Bool
            | Scalar::Option
            | Scalar::Result
            | Scalar::Str) => Ok(value),
            owner if owner.owned_value().is_some() => Ok(owner.owned_value().unwrap()),
            _ => Err(unsupported(
                span,
                format!("borrowed tissue `{ty}` is outside native MIR"),
            )),
        },
        _ => Err(unsupported(
            span,
            format!("tissue `{ty}` is outside scalar MIR"),
        )),
    }
}

fn vector_tissue(ty: &Ty, item: &Ty, span: Span) -> Result<Scalar, LowerError> {
    let item = match item {
        // Shared scalar references already lower to value snapshots.
        Ty::Ref {
            mutable: false,
            inner,
        } if matches!(ty, Ty::Array(..) | Ty::Slice(_))
            && matches!(
                inner.as_ref(),
                Ty::Int | Ty::Float | Ty::Char | Ty::Bool | Ty::Str
            ) =>
        {
            inner.as_ref()
        }
        Ty::Ref { .. } => {
            return Err(unsupported(
                span,
                format!("collection tissue `{ty}` is outside native MIR"),
            ));
        }
        item => item,
    };
    match scalar(item, span).ok() {
        Some(Scalar::Int) => Ok(Scalar::Handle),
        Some(Scalar::Float) => Ok(Scalar::Vector(crate::VectorElement::Float)),
        Some(Scalar::Char) => Ok(Scalar::Vector(crate::VectorElement::Char)),
        Some(Scalar::Str) => Ok(Scalar::StrVec),
        Some(Scalar::Bool) => Ok(Scalar::Vector(crate::VectorElement::Bool)),
        Some(Scalar::Record) => Ok(Scalar::Vector(crate::VectorElement::Record)),
        Some(Scalar::Option) => Ok(Scalar::Vector(crate::VectorElement::Option)),
        Some(Scalar::Result) => Ok(Scalar::Vector(crate::VectorElement::Result)),
        Some(item) if item.is_collection() => Ok(Scalar::Vector(crate::VectorElement::Collection)),
        _ => Err(unsupported(
            span,
            format!("collection tissue `{ty}` is outside native MIR"),
        )),
    }
}

fn payload_tissue(ty: &Ty, span: Span) -> Result<Scalar, LowerError> {
    let tissue = scalar(ty, span)?;
    if tissue.is_native_payload() {
        Ok(tissue)
    } else {
        Err(unsupported(
            span,
            format!("variant payload tissue `{ty}` is outside native MIR"),
        ))
    }
}

fn integer(ty: &Ty) -> bool {
    matches!(ty, Ty::Int | Ty::Parameter { .. })
}

impl Context<'_> {
    fn value_tissue(&self, ty: &Ty, span: Span) -> Result<Scalar, LowerError> {
        if matches!(ty, Ty::Named(..))
            && self.inferred.fields(ty).is_some_and(|fields| {
                fields
                    .iter()
                    .any(|(_, field)| records::mutable_field(field))
            })
        {
            Ok(Scalar::LocalRecord)
        } else {
            scalar(ty, span)
        }
    }

    fn optional_scalar(&self, ty: &Ty, span: Span) -> Result<Option<Scalar>, LowerError> {
        if *ty == Ty::Void {
            return Ok(None);
        }
        self.value_tissue(ty, span).map(Some)
    }
}
