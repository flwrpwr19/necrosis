//! Structural, type, and data-flow verification for scalar MIR.

mod availability;

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;

use self::availability::{Availability, ReturnedBorrows};
use crate::{
    Binary, BlockId, Callee, Function, InstructionKind, Intrinsic, OwnerSlot, Program, Scalar,
    TempId, Terminator, Unary, Value, VectorOperation, VerifyError,
};

impl Program {
    /// Check scalar MIR invariants before handing the program to a backend.
    ///
    /// # Errors
    ///
    /// Reports the first invalid signature, control-flow edge, or operation.
    pub fn verify(&self) -> Result<(), VerifyError> {
        let mut functions = BTreeMap::new();
        for function in &self.functions {
            let context = Location::function(function);
            context.require(
                function.parameters <= function.locals.len(),
                "parameter count exceeds local slots",
            )?;
            context.require(!function.blocks.is_empty(), "function has no entry block")?;
            context.require(
                functions.insert(function.symbol.0, function).is_none(),
                "duplicate rite symbol",
            )?;
            verify_shape(function)?;
        }
        self.verify_c_exports()?;
        let returned = availability::returned_borrows(&self.functions);
        for function in &self.functions {
            verify_function(function, &functions, &returned)?;
        }
        Ok(())
    }

    /// Verify ABI metadata for exported C rites.
    ///
    /// # Errors
    /// Reports an invalid signature, reserved name, duplicate name, or missing body.
    pub fn verify_c_exports(&self) -> Result<(), VerifyError> {
        let mut exports = BTreeSet::new();
        for function in self.functions.iter().filter(|function| function.c_export) {
            let context = Location::function(function);
            context.require(
                crate::valid_c_export_name(&function.name),
                "invalid C export name",
            )?;
            context.require(exports.insert(&function.name), "duplicate C export name")?;
            context.require(
                function.parameters <= function.locals.len()
                    && function.locals[..function.parameters]
                        .iter()
                        .all(|ty| *ty == Scalar::Int)
                    && matches!(function.return_type, None | Some(Scalar::Int))
                    && !function.blocks.is_empty()
                    && function
                        .blocks
                        .iter()
                        .all(|block| block.terminator != Terminator::Extern),
                "C export requires an integer/void signature and a body",
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Location<'a> {
    function: &'a Function,
    block: Option<BlockId>,
    span: Span,
}

impl<'a> Location<'a> {
    fn function(function: &'a Function) -> Self {
        Self {
            function,
            block: None,
            span: function.span,
        }
    }

    fn block(function: &'a Function, index: usize) -> Self {
        Self {
            block: Some(BlockId(index)),
            ..Self::function(function)
        }
    }

    fn instruction(self, span: Span) -> Self {
        Self { span, ..self }
    }

    fn problem(self, message: impl Into<String>) -> VerifyError {
        VerifyError {
            symbol: self.function.symbol,
            block: self.block,
            span: self.span,
            message: message.into(),
        }
    }

    fn require(self, condition: bool, message: &str) -> Result<(), VerifyError> {
        if condition {
            Ok(())
        } else {
            Err(self.problem(message))
        }
    }

    fn output(self, out: TempId, expected: Scalar, description: &str) -> Result<(), VerifyError> {
        self.require(
            self.function.temporaries.get(out.0) == Some(&expected),
            description,
        )
    }

    fn value(self, value: Value, available: &Availability) -> Result<Scalar, VerifyError> {
        match value {
            Value::Int(_) => Ok(Scalar::Int),
            Value::Float(_) => Ok(Scalar::Float),
            Value::Char(_) => Ok(Scalar::Char),
            Value::Bool(_) => Ok(Scalar::Bool),
            Value::Temp(id) => {
                let ty = self
                    .function
                    .temporaries
                    .get(id.0)
                    .ok_or_else(|| self.problem(format!("unknown temporary {}", id.0)))?;
                if available.temporaries[id.0] {
                    Ok(*ty)
                } else {
                    Err(self.problem(format!("temporary {} is not available on every path", id.0)))
                }
            }
        }
    }
}

fn verify_function(
    function: &Function,
    functions: &BTreeMap<usize, &Function>,
    returned: &ReturnedBorrows,
) -> Result<(), VerifyError> {
    for (index, incoming) in availability::entries(function, returned)
        .into_iter()
        .enumerate()
    {
        let location = Location::block(function, index);
        let mut available = incoming.ok_or_else(|| location.problem("unreachable block"))?;
        let block = &function.blocks[index];
        for instruction in &block.instructions {
            verify_instruction(
                location.instruction(instruction.span),
                &instruction.kind,
                &available,
                functions,
            )?;
            available.apply(function, &instruction.kind, returned);
        }
        match block.terminator {
            Terminator::Branch { condition, .. } => location.require(
                location.value(condition, &available)? == Scalar::Bool,
                "branch condition must be Boolean",
            )?,
            Terminator::Switch {
                input, ref cases, ..
            } => {
                let ty = location.value(input, &available)?;
                location.require(
                    matches!(ty, Scalar::Int | Scalar::Bool),
                    "switch requires an int or bool input",
                )?;
                let mut keys = BTreeSet::new();
                for &(key, _) in cases {
                    location.require(
                        ty != Scalar::Bool || matches!(key, 0 | 1),
                        "Boolean switch cases must be 0 or 1",
                    )?;
                    location.require(keys.insert(key), "switch has a duplicate case")?;
                }
            }
            Terminator::Return(value) => {
                let ty = value
                    .map(|value| location.value(value, &available))
                    .transpose()?;
                location.require(
                    ty == function.return_type,
                    "return value does not match the rite signature",
                )?;
                location.require(
                    !value.is_some_and(|value| available.frame_borrow(value)),
                    "return value borrows a local in the current frame",
                )?;
            }
            Terminator::Panic(message) => location.require(
                location.value(message, &available)? == Scalar::Str,
                "panic requires a str message",
            )?,
            Terminator::Jump(_) => {}
            Terminator::Extern => location.require(
                index == 0
                    && function.blocks.len() == 1
                    && block.instructions.is_empty()
                    && function.temporaries.is_empty()
                    && function.locals.len() == function.parameters
                    && function.locals.iter().all(|ty| *ty == Scalar::Int)
                    && matches!(function.return_type, None | Some(Scalar::Int)),
                "external C declaration must have an integer/void signature and no body",
            )?,
        }
    }
    Ok(())
}

fn verify_shape(function: &Function) -> Result<(), VerifyError> {
    let mut definitions = vec![false; function.temporaries.len()];
    for (index, block) in function.blocks.iter().enumerate() {
        let location = Location::block(function, index);
        for target in successors(&block.terminator) {
            location.require(
                target.0 < function.blocks.len(),
                "block target is out of range",
            )?;
            location.require(target.0 != 0, "entry block cannot have incoming edges")?;
        }
        for instruction in &block.instructions {
            let location = location.instruction(instruction.span);
            if let Some(out) = definition(&instruction.kind) {
                let seen = definitions
                    .get_mut(out.0)
                    .ok_or_else(|| location.problem("instruction defines an unknown temporary"))?;
                location.require(!*seen, "temporary is defined more than once")?;
                *seen = true;
            }
            if let InstructionKind::Store { local, .. } = instruction.kind {
                location.require(
                    local.0 < function.locals.len(),
                    "store targets an unknown local",
                )?;
            }
        }
    }
    Location::function(function).require(
        definitions.into_iter().all(|defined| defined),
        "temporary has no definition",
    )
}

fn verify_instruction(
    location: Location<'_>,
    kind: &InstructionKind,
    available: &Availability,
    functions: &BTreeMap<usize, &Function>,
) -> Result<(), VerifyError> {
    match kind {
        InstructionKind::String { out, .. } => {
            location.output(*out, Scalar::Str, "string constant must produce str")
        }
        InstructionKind::Load { out, local } => {
            let ty = location
                .function
                .locals
                .get(local.0)
                .ok_or_else(|| location.problem("load reads an unknown local"))?;
            location.require(
                available.locals[local.0],
                "local is not initialized on every path",
            )?;
            location.require(
                ty.owned_value().is_none(),
                "owned locals require take_owned or read_owned",
            )?;
            location.output(*out, *ty, "load result does not match the local tissue")
        }
        InstructionKind::Store { local, value } => location.require(
            location.value(*value, available)? == location.function.locals[local.0],
            "store value does not match the local tissue",
        ),
        InstructionKind::BorrowLocal { .. }
        | InstructionKind::LoadRef { .. }
        | InstructionKind::StoreRef { .. } => verify_reference(location, kind, available),
        InstructionKind::TakeOwned { out, local } => {
            let tissue = verify_owner(location, OwnerSlot::Local(*local), available, true)?;
            location.output(*out, tissue, "take_owned must preserve the owner tissue")
        }
        InstructionKind::ReadOwned { out, place } => {
            let tissue = verify_owner(location, *place, available, true)?;
            location.output(
                *out,
                tissue.owned_value().unwrap(),
                "read_owned must match the payload tissue",
            )
        }
        InstructionKind::DropOwned { place } => {
            location.require(
                !matches!(place, OwnerSlot::Through(_)),
                "a referenced owner can only be dropped by its own slot",
            )?;
            verify_owner(location, *place, available, false).map(drop)
        }
        InstructionKind::Release { local } => location.require(
            location
                .function
                .locals
                .get(local.0)
                .is_some_and(|tissue| tissue.is_counted()),
            "release requires a counted local",
        ),
        InstructionKind::OwnedCollection {
            out,
            place,
            op,
            args,
        } => verify_owned_collection(location, *out, *place, *op, args, available),
        InstructionKind::OwnedVector {
            out,
            place,
            op,
            args,
        } => verify_owned_vector(location, *out, *place, *op, args, available),
        InstructionKind::Unary { out, op, input } => {
            let ty = location.value(*input, available)?;
            let result = match (op, ty) {
                (Unary::Neg, Scalar::Int | Scalar::Float) | (Unary::Not, Scalar::Bool) => Some(ty),
                (Unary::ToFloat, Scalar::Int) => Some(Scalar::Float),
                (Unary::ToInt, Scalar::Float) => Some(Scalar::Int),
                _ => None,
            };
            location.require(result.is_some(), "unary operand has the wrong tissue")?;
            location.output(
                *out,
                result.unwrap_or(ty),
                "unary result has the wrong tissue",
            )
        }
        InstructionKind::Binary {
            out,
            op,
            left,
            right,
        } => verify_binary(location, *out, *op, *left, *right, available),
        InstructionKind::Call { out, callee, args } => {
            verify_call(location, *out, *callee, args, available, functions)
        }
    }
}

fn verify_reference(
    location: Location<'_>,
    kind: &InstructionKind,
    available: &Availability,
) -> Result<(), VerifyError> {
    match kind {
        InstructionKind::BorrowLocal { out, local } => {
            let ty = location
                .function
                .locals
                .get(local.0)
                .and_then(|ty| ty.mutable_reference())
                .ok_or_else(|| location.problem("local tissue cannot be mutably borrowed"))?;
            location.require(
                available.locals[local.0],
                "borrowed local is not initialized on every path",
            )?;
            location.output(*out, ty, "borrow result does not match the local tissue")
        }
        InstructionKind::LoadRef { out, reference } => {
            let ty = location
                .value(*reference, available)?
                .referent()
                .ok_or_else(|| location.problem("load_ref requires a mutable reference"))?;
            location.require(
                ty.owned_value().is_none(),
                "a referenced owner requires read_owned",
            )?;
            location.output(
                *out,
                ty,
                "load_ref result does not match the referent tissue",
            )
        }
        InstructionKind::StoreRef { reference, value } => {
            let target = location.value(*reference, available)?.referent();
            location.require(
                target == Some(location.value(*value, available)?),
                "store_ref requires a mutable reference and a matching value",
            )
        }
        _ => unreachable!("only reference instructions are passed here"),
    }
}

fn verify_binary(
    location: Location<'_>,
    out: TempId,
    op: Binary,
    left: Value,
    right: Value,
    available: &Availability,
) -> Result<(), VerifyError> {
    let left = location.value(left, available)?;
    let right = location.value(right, available)?;
    let numeric = matches!(left, Scalar::Int | Scalar::Float);
    let (supported, result) = match op {
        Binary::Add | Binary::Sub | Binary::Mul | Binary::Div | Binary::Rem => (numeric, left),
        Binary::BitAnd | Binary::BitOr | Binary::BitXor | Binary::Shl | Binary::Shr => {
            (left == Scalar::Int, Scalar::Int)
        }
        Binary::Lt | Binary::Le | Binary::Gt | Binary::Ge => {
            let ordered = numeric || matches!(left, Scalar::Char | Scalar::Str);
            (ordered, Scalar::Bool)
        }
        Binary::Eq | Binary::Ne => (
            numeric || matches!(left, Scalar::Bool | Scalar::Char | Scalar::Str),
            Scalar::Bool,
        ),
    };
    location.require(
        supported && left == right,
        "binary operands have the wrong tissue",
    )?;
    location.output(out, result, "binary result has the wrong tissue")
}

fn verify_owner(
    location: Location<'_>,
    place: OwnerSlot,
    available: &Availability,
    needs_value: bool,
) -> Result<Scalar, VerifyError> {
    let (tissue, initialized) = match place {
        OwnerSlot::Local(id) => (
            location.function.locals.get(id.0),
            available.locals.get(id.0),
        ),
        OwnerSlot::Temp(id) | OwnerSlot::Through(id) => (
            location.function.temporaries.get(id.0),
            available.temporaries.get(id.0),
        ),
    };
    let tissue = tissue
        .copied()
        .and_then(|tissue| match place {
            OwnerSlot::Through(_) => tissue.referent(),
            OwnerSlot::Local(_) | OwnerSlot::Temp(_) => Some(tissue),
        })
        .filter(|tissue| tissue.owned_value().is_some())
        .ok_or_else(|| location.problem("operation requires an owned slot"))?;
    location.require(
        !needs_value || initialized == Some(&true),
        "owner is not live on every path",
    )?;
    Ok(tissue)
}

fn verify_rite_arguments(
    location: Location<'_>,
    target: &Function,
    arguments: &[Value],
    available: &Availability,
) -> Result<(), VerifyError> {
    location.require(
        arguments.len() == target.parameters,
        "call has the wrong argument count",
    )?;
    let mut owners = BTreeSet::new();
    for (&argument, &parameter) in arguments.iter().zip(&target.locals) {
        location.require(
            location.value(argument, available)? == parameter,
            "call argument has the wrong tissue",
        )?;
        if let Value::Temp(id) = argument {
            location.require(
                parameter.owned_value().is_none() || owners.insert(id.0),
                "owner is moved more than once in the call",
            )?;
        }
    }
    Ok(())
}

fn verify_owned_vector(
    location: Location<'_>,
    out: Option<TempId>,
    place: OwnerSlot,
    op: VectorOperation,
    args: &[Value],
    available: &Availability,
) -> Result<(), VerifyError> {
    let element = verify_owner(location, place, available, true)?
        .owned_value()
        .and_then(Scalar::vector_element)
        .ok_or_else(|| location.problem("operation requires an owned vector"))?;
    let (inputs, result) = op.signature(element);
    let actual = args
        .iter()
        .map(|&arg| location.value(arg, available))
        .collect::<Result<Vec<_>, _>>()?;
    location.require(
        inputs.len() == actual.len()
            && std::iter::zip(&actual, &inputs).all(|(actual, input)| actual.is_held_as(*input)),
        "owned vector operand has the wrong tissue",
    )?;
    let given = out.map(|id| location.function.temporaries[id.0]);
    location.require(
        given
            .zip(result)
            .map_or(given == result, |(given, result)| given.is_held_as(result)),
        "owned vector result has the wrong tissue",
    )
}

fn verify_assertion(
    location: Location<'_>,
    arguments: &[Value],
    available: &Availability,
) -> Result<(), VerifyError> {
    let [left, right] = arguments else {
        return Err(location.problem("assert_eq requires two arguments"));
    };
    let left = location.value(*left, available)?;
    let right = location.value(*right, available)?;
    location.require(
        matches!(
            left,
            Scalar::Int | Scalar::Float | Scalar::Char | Scalar::Bool | Scalar::Str
        ) && left == right,
        "assert_eq requires matching int, float, char, bool, or str operands",
    )
}

fn verify_call(
    location: Location<'_>,
    out: Option<TempId>,
    callee: Callee,
    arguments: &[Value],
    available: &Availability,
    functions: &BTreeMap<usize, &Function>,
) -> Result<(), VerifyError> {
    let actual = out.map(|id| location.function.temporaries[id.0]);
    let expected = match callee {
        Callee::Rite(symbol) => {
            let target = functions
                .get(&symbol.0)
                .ok_or_else(|| location.problem("call targets an unknown rite"))?;
            verify_rite_arguments(location, target, arguments, available)?;
            target.return_type
        }
        Callee::Intrinsic(intrinsic @ (Intrinsic::Println | Intrinsic::Display)) => {
            verify_display(location, intrinsic, arguments, available)?
        }
        Callee::Intrinsic(Intrinsic::AssertEq) => {
            verify_assertion(location, arguments, available)?;
            None
        }
        Callee::Intrinsic(
            intrinsic @ (Intrinsic::RecordNew | Intrinsic::RecordSet | Intrinsic::RecordGet),
        ) => {
            return verify_record_access(location, intrinsic, arguments, available, actual);
        }
        Callee::Intrinsic(
            intrinsic @ (Intrinsic::OptionSome
            | Intrinsic::ResultOk
            | Intrinsic::OptionPayload
            | Intrinsic::ResultPayload),
        ) => {
            return verify_variant_access(location, intrinsic, arguments, available, actual);
        }
        Callee::Intrinsic(
            intrinsic @ (Intrinsic::TypedVecNew
            | Intrinsic::TypedVecPush
            | Intrinsic::TypedVecGet
            | Intrinsic::TypedVecPop
            | Intrinsic::TypedVecLen
            | Intrinsic::TypedVecIndex
            | Intrinsic::TypedVecSet),
        ) => {
            return verify_typed_vector(location, intrinsic, arguments, available, actual);
        }
        Callee::Intrinsic(intrinsic @ (Intrinsic::VecRead | Intrinsic::VecWrite)) => {
            return verify_unchecked_access(location, intrinsic, arguments, available, actual);
        }
        Callee::Intrinsic(
            op @ (Intrinsic::OwnVector
            | Intrinsic::OwnCollection
            | Intrinsic::OwnAggregate
            | Intrinsic::OwnBits),
        ) => {
            return verify_owner_allocation(location, op, arguments, available, actual);
        }
        Callee::Intrinsic(
            intrinsic @ (Intrinsic::MapNew
            | Intrinsic::MapInsert
            | Intrinsic::MapGet
            | Intrinsic::MapLen),
        ) => {
            return verify_map(location, intrinsic, arguments, available, actual);
        }
        Callee::Intrinsic(
            intrinsic @ (Intrinsic::SetNew
            | Intrinsic::SetInsert
            | Intrinsic::SetContains
            | Intrinsic::SetLen),
        ) => {
            return verify_set(location, intrinsic, arguments, available, actual);
        }
        Callee::Intrinsic(
            intrinsic @ (Intrinsic::QueueNew
            | Intrinsic::QueuePush
            | Intrinsic::QueuePop
            | Intrinsic::QueuePeek
            | Intrinsic::QueueLen),
        ) => return verify_queue(location, intrinsic, arguments, available, actual),
        Callee::Intrinsic(intrinsic) => {
            let (inputs, output) = intrinsic_signature(intrinsic);
            location.require(
                arguments.len() == inputs.len(),
                "intrinsic has the wrong argument count",
            )?;
            for (&value, &input) in arguments.iter().zip(inputs) {
                location.require(
                    location.value(value, available)? == input,
                    "intrinsic argument has the wrong tissue",
                )?;
            }
            output
        }
    };
    location.require(
        actual == expected,
        "call result does not match the callee signature",
    )
}

fn verify_display(
    location: Location<'_>,
    intrinsic: Intrinsic,
    arguments: &[Value],
    available: &Availability,
) -> Result<Option<Scalar>, VerifyError> {
    let [argument] = arguments else {
        return Err(location.problem("print or display requires one argument"));
    };
    location.require(
        matches!(
            location.value(*argument, available)?,
            Scalar::Int | Scalar::Float | Scalar::Char | Scalar::Bool | Scalar::Str
        ),
        "print or display argument has an unsupported tissue",
    )?;
    Ok((intrinsic == Intrinsic::Display).then_some(Scalar::Str))
}

fn verify_owner_allocation(
    location: Location<'_>,
    op: Intrinsic,
    arguments: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    if arguments.is_empty() && matches!(op, Intrinsic::OwnVector | Intrinsic::OwnCollection) {
        return location.require(
            actual
                .and_then(Scalar::owned_value)
                .is_some_and(|tissue| payload_matches_allocator(op, tissue)),
            "empty owned collection requires a matching owned result",
        );
    }
    let [source] = arguments else {
        return Err(location.problem("allocating an owner requires one argument"));
    };
    let tissue = location.value(*source, available)?;
    location.require(
        payload_matches_allocator(op, tissue) && tissue.owned() == actual,
        "allocating an owner must preserve its tissue",
    )
}

fn payload_matches_allocator(op: Intrinsic, tissue: Scalar) -> bool {
    match op {
        Intrinsic::OwnVector => tissue.vector_element().is_some(),
        Intrinsic::OwnBits => matches!(
            tissue,
            Scalar::Int | Scalar::Float | Scalar::Char | Scalar::Bool
        ),
        Intrinsic::OwnAggregate => {
            matches!(tissue, Scalar::Record | Scalar::Option | Scalar::Result)
        }
        _ => {
            tissue.map_tissues().is_some()
                || tissue.set_tissue().is_some()
                || tissue.queue_tissue().is_some()
        }
    }
}

fn verify_owned_collection(
    location: Location<'_>,
    out: Option<TempId>,
    place: OwnerSlot,
    op: Intrinsic,
    args: &[Value],
    available: &Availability,
) -> Result<(), VerifyError> {
    let tissue = verify_owner(location, place, available, true)?
        .owned_value()
        .expect("verified owner");
    let actual = out.map(|id| location.function.temporaries[id.0]);
    match op {
        Intrinsic::MapInsert | Intrinsic::MapGet | Intrinsic::MapLen => {
            verify_map_operation(location, op, tissue, args, available, actual)
        }
        Intrinsic::SetInsert | Intrinsic::SetContains | Intrinsic::SetLen => {
            verify_set_operation(location, op, tissue, args, available, actual)
        }
        Intrinsic::QueuePush | Intrinsic::QueuePop | Intrinsic::QueuePeek | Intrinsic::QueueLen => {
            verify_queue_operation(location, op, tissue, args, available, actual)
        }
        _ => Err(location.problem("invalid operation on an owned collection")),
    }
}

fn verify_queue(
    location: Location<'_>,
    intrinsic: Intrinsic,
    arguments: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    if intrinsic == Intrinsic::QueueNew {
        return location.require(
            arguments.is_empty() && actual.and_then(Scalar::queue_tissue).is_some(),
            "queue construction requires a queue result and no arguments",
        );
    }
    let [queue, rest @ ..] = arguments else {
        return Err(location.problem("queue operation requires a queue receiver"));
    };
    verify_queue_operation(
        location,
        intrinsic,
        location.value(*queue, available)?,
        rest,
        available,
        actual,
    )
}

fn verify_queue_operation(
    location: Location<'_>,
    intrinsic: Intrinsic,
    receiver: Scalar,
    rest: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    let element = receiver
        .queue_tissue()
        .ok_or_else(|| location.problem("queue operation requires a queue receiver"))?;
    let valid = match (intrinsic, rest) {
        (Intrinsic::QueuePush, [value]) => {
            location.value(*value, available)?.is_held_as(element) && actual.is_none()
        }
        (Intrinsic::QueuePeek | Intrinsic::QueuePop, []) => actual == Some(Scalar::Option),
        (Intrinsic::QueueLen, []) => actual == Some(Scalar::Int),
        _ => return Err(location.problem("queue operation has the wrong argument count")),
    };
    location.require(valid, "queue operation does not match its element tissue")
}

fn verify_set(
    location: Location<'_>,
    intrinsic: Intrinsic,
    arguments: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    if intrinsic == Intrinsic::SetNew {
        return location.require(
            arguments.is_empty() && actual.and_then(Scalar::set_tissue).is_some(),
            "set construction requires a set result and no arguments",
        );
    }
    let [set, rest @ ..] = arguments else {
        return Err(location.problem("set operation requires a set receiver"));
    };
    verify_set_operation(
        location,
        intrinsic,
        location.value(*set, available)?,
        rest,
        available,
        actual,
    )
}

fn verify_set_operation(
    location: Location<'_>,
    intrinsic: Intrinsic,
    receiver: Scalar,
    rest: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    let Some(element) = receiver.set_tissue() else {
        return Err(location.problem("set operation requires a set receiver"));
    };
    let valid = match (intrinsic, rest) {
        (Intrinsic::SetInsert | Intrinsic::SetContains, [value]) => {
            location.value(*value, available)? == element && actual == Some(Scalar::Bool)
        }
        (Intrinsic::SetLen, []) => actual == Some(Scalar::Int),
        _ => return Err(location.problem("set operation has the wrong argument count")),
    };
    location.require(valid, "set operation does not match its element tissue")
}

fn verify_map(
    location: Location<'_>,
    intrinsic: Intrinsic,
    arguments: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    if intrinsic == Intrinsic::MapNew {
        return location.require(
            arguments.is_empty() && actual.and_then(Scalar::map_tissues).is_some(),
            "map construction requires a map result and no arguments",
        );
    }
    let [map, rest @ ..] = arguments else {
        return Err(location.problem("map operation requires a map receiver"));
    };
    verify_map_operation(
        location,
        intrinsic,
        location.value(*map, available)?,
        rest,
        available,
        actual,
    )
}

fn verify_map_operation(
    location: Location<'_>,
    intrinsic: Intrinsic,
    receiver: Scalar,
    rest: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    let Some((key, value)) = receiver.map_tissues() else {
        return Err(location.problem("map operation requires a map receiver"));
    };
    let valid = match (intrinsic, rest) {
        (Intrinsic::MapInsert, [entry_key, entry_value]) => {
            location.value(*entry_key, available)? == key
                && location.value(*entry_value, available)?.is_held_as(value)
                && actual.is_none()
        }
        (Intrinsic::MapGet, [entry_key]) => {
            location.value(*entry_key, available)? == key && actual == Some(Scalar::Option)
        }
        (Intrinsic::MapLen, []) => actual == Some(Scalar::Int),
        _ => return Err(location.problem("map operation has the wrong argument count")),
    };
    location.require(
        valid,
        "map operation does not match its key or value tissue",
    )
}

fn verify_typed_vector(
    location: Location<'_>,
    intrinsic: Intrinsic,
    arguments: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    if intrinsic == Intrinsic::TypedVecNew {
        return location.require(
            arguments.is_empty() && matches!(actual, Some(Scalar::Vector(_))),
            "typed vector construction requires a vector result and no arguments",
        );
    }
    let [vector, rest @ ..] = arguments else {
        return Err(location.problem("typed vector operation requires a vector receiver"));
    };
    let Scalar::Vector(element) = location.value(*vector, available)? else {
        return Err(location.problem("typed vector operation requires a vector receiver"));
    };
    let valid = match (intrinsic, rest) {
        (Intrinsic::TypedVecPush, [value]) => {
            location
                .value(*value, available)?
                .is_held_as(element.tissue())
                && actual.is_none()
        }
        (Intrinsic::TypedVecGet | Intrinsic::TypedVecIndex, [index]) => {
            let expected = if intrinsic == Intrinsic::TypedVecGet {
                Scalar::Option
            } else {
                element.tissue()
            };
            location.value(*index, available)? == Scalar::Int
                && actual.is_some_and(|actual| actual.is_held_as(expected))
        }
        (Intrinsic::TypedVecSet, [index, value]) => {
            location.value(*index, available)? == Scalar::Int
                && location
                    .value(*value, available)?
                    .is_held_as(element.tissue())
                && actual.is_none()
        }
        (Intrinsic::TypedVecPop, []) => actual == Some(Scalar::Option),
        (Intrinsic::TypedVecLen, []) => actual == Some(Scalar::Int),
        _ => return Err(location.problem("typed vector operation has the wrong argument count")),
    };
    location.require(
        valid,
        "typed vector operation does not match its element tissue",
    )
}

/// The accesses without checks are for elements that are not counted.
fn verify_unchecked_access(
    location: Location<'_>,
    intrinsic: Intrinsic,
    arguments: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    let [vector, index, rest @ ..] = arguments else {
        return Err(location.problem("vector access requires a vector and an index"));
    };
    let element = match location.value(*vector, available)? {
        Scalar::Handle => Some(Scalar::Int),
        Scalar::Vector(element) => Some(element.tissue()).filter(|tissue| !tissue.is_counted()),
        _ => None,
    };
    let valid = match (intrinsic, rest) {
        (Intrinsic::VecRead, []) => actual == element,
        (Intrinsic::VecWrite, [value]) => {
            actual.is_none() && Some(location.value(*value, available)?) == element
        }
        _ => return Err(location.problem("vector access has the wrong argument count")),
    };
    location.require(
        element.is_some() && valid && location.value(*index, available)? == Scalar::Int,
        "vector access does not match an element tissue that is not counted",
    )
}

fn verify_variant_access(
    location: Location<'_>,
    intrinsic: Intrinsic,
    arguments: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    let [value] = arguments else {
        return Err(location.problem("variant construction or projection requires one argument"));
    };
    let input = location.value(*value, available)?;
    let container = if matches!(intrinsic, Intrinsic::OptionSome | Intrinsic::OptionPayload) {
        Scalar::Option
    } else {
        Scalar::Result
    };
    let valid = if matches!(intrinsic, Intrinsic::OptionSome | Intrinsic::ResultOk) {
        input.is_native_payload() && actual == Some(container)
    } else {
        input == container && actual.is_some_and(Scalar::is_native_payload)
    };
    location.require(valid, "invalid native variant payload tissue")
}

fn verify_record_access(
    location: Location<'_>,
    intrinsic: Intrinsic,
    arguments: &[Value],
    available: &Availability,
    actual: Option<Scalar>,
) -> Result<(), VerifyError> {
    if intrinsic == Intrinsic::RecordNew {
        return location.require(
            matches!(arguments, [Value::Int(_) | Value::Temp(_)])
                && location.value(arguments[0], available)? == Scalar::Int
                && matches!(actual, Some(Scalar::Record | Scalar::LocalRecord)),
            "record construction requires an integer size and a record result",
        );
    }
    let [record, index, payload @ ..] = arguments else {
        return Err(location.problem("record access requires a record and an index"));
    };
    let initialized_here = available.is_current_frame(*record);
    let record = location.value(*record, available)?;
    location.require(
        matches!(record, Scalar::Record | Scalar::LocalRecord)
            && location.value(*index, available)? == Scalar::Int,
        "record access requires a record and an integer index",
    )?;
    let field_allowed = |field: Scalar| {
        field.is_native_payload() || (record == Scalar::LocalRecord && field.referent().is_some())
    };
    match (intrinsic, payload) {
        (Intrinsic::RecordSet, [value]) => {
            let field = location.value(*value, available)?;
            location.require(
                actual.is_none() && field_allowed(field),
                "record initialization requires a supported field and returns nothing",
            )?;
            location.require(
                field.referent().is_none() || initialized_here,
                "stack references can only initialize a record created in the current rite",
            )
        }
        (Intrinsic::RecordGet, []) => location.require(
            actual.is_some_and(field_allowed),
            "record projection must produce a supported field",
        ),
        _ => Err(location.problem("record access has the wrong argument count")),
    }
}

fn intrinsic_signature(intrinsic: Intrinsic) -> (&'static [Scalar], Option<Scalar>) {
    match intrinsic {
        Intrinsic::VecNew => (&[], Some(Scalar::Handle)),
        Intrinsic::StrVecNew | Intrinsic::Args => (&[], Some(Scalar::StrVec)),
        Intrinsic::StrVecPush => (&[Scalar::StrVec, Scalar::Str], None),
        Intrinsic::StrVecGet => (&[Scalar::StrVec, Scalar::Int], Some(Scalar::Option)),
        Intrinsic::StrVecPop => (&[Scalar::StrVec], Some(Scalar::Option)),
        Intrinsic::StrVecLen => (&[Scalar::StrVec], Some(Scalar::Int)),
        Intrinsic::StrVecSet => (&[Scalar::StrVec, Scalar::Int, Scalar::Str], None),
        Intrinsic::StrVecIndex => (&[Scalar::StrVec, Scalar::Int], Some(Scalar::Str)),
        Intrinsic::VecPush => (&[Scalar::Handle, Scalar::Int], None),
        Intrinsic::VecGet => (&[Scalar::Handle, Scalar::Int], Some(Scalar::Option)),
        Intrinsic::VecSet => (&[Scalar::Handle, Scalar::Int, Scalar::Int], None),
        Intrinsic::VecPop => (&[Scalar::Handle], Some(Scalar::Option)),
        Intrinsic::OptionNone => (&[], Some(Scalar::Option)),
        Intrinsic::OptionIsSome => (&[Scalar::Option], Some(Scalar::Bool)),
        Intrinsic::OptionInt => (&[Scalar::Option], Some(Scalar::Int)),
        Intrinsic::Len => (&[Scalar::Handle], Some(Scalar::Int)),
        Intrinsic::Index => (&[Scalar::Handle, Scalar::Int], Some(Scalar::Int)),
        Intrinsic::Eprintln | Intrinsic::Print => (&[Scalar::Str], None),
        Intrinsic::StrConcat => (&[Scalar::Str, Scalar::Str], Some(Scalar::Str)),
        Intrinsic::StrUppercase | Intrinsic::StrTrim => (&[Scalar::Str], Some(Scalar::Str)),
        Intrinsic::StrSlice => (
            &[Scalar::Str, Scalar::Int, Scalar::Int],
            Some(Scalar::Option),
        ),
        Intrinsic::StrParse => (&[Scalar::Str], Some(Scalar::Option)),
        Intrinsic::StrByteAt => (&[Scalar::Str, Scalar::Int], Some(Scalar::Option)),
        Intrinsic::StrFromBytes => (&[Scalar::Handle], Some(Scalar::Result)),
        Intrinsic::StrSplit => (&[Scalar::Str, Scalar::Str], Some(Scalar::StrVec)),
        Intrinsic::FormatJoin => (&[Scalar::StrVec], Some(Scalar::Str)),
        Intrinsic::StrLen => (&[Scalar::Str], Some(Scalar::Int)),
        Intrinsic::ResultOkStr | Intrinsic::ResultErr | Intrinsic::ReadToString => {
            (&[Scalar::Str], Some(Scalar::Result))
        }
        Intrinsic::ResultIsOk => (&[Scalar::Result], Some(Scalar::Bool)),
        Intrinsic::ResultInt => (&[Scalar::Result], Some(Scalar::Int)),
        Intrinsic::ResultStr | Intrinsic::ResultError => (&[Scalar::Result], Some(Scalar::Str)),
        Intrinsic::Write => (&[Scalar::Str, Scalar::Str], Some(Scalar::Result)),
        Intrinsic::WriteBytes | Intrinsic::ReadBytes => {
            (&[Scalar::Str, Scalar::Handle], Some(Scalar::Result))
        }
        Intrinsic::ReadLine | Intrinsic::ReadAll => (&[], Some(Scalar::Result)),
        Intrinsic::OwnStr => (&[Scalar::Str], Some(Scalar::OwnedStr)),
        _ => unreachable!("intrinsic has a dedicated signature check"),
    }
}

/// The temporary that an instruction assigns, if any.
#[must_use]
pub fn definition(kind: &InstructionKind) -> Option<TempId> {
    match kind {
        InstructionKind::String { out, .. }
        | InstructionKind::Load { out, .. }
        | InstructionKind::BorrowLocal { out, .. }
        | InstructionKind::LoadRef { out, .. }
        | InstructionKind::TakeOwned { out, .. }
        | InstructionKind::ReadOwned { out, .. }
        | InstructionKind::Unary { out, .. }
        | InstructionKind::Binary { out, .. } => Some(*out),
        InstructionKind::Call { out, .. }
        | InstructionKind::OwnedVector { out, .. }
        | InstructionKind::OwnedCollection { out, .. } => *out,
        InstructionKind::Store { .. }
        | InstructionKind::StoreRef { .. }
        | InstructionKind::DropOwned { .. }
        | InstructionKind::Release { .. } => None,
    }
}

/// Temporaries an instruction reads, apart from an owner it works on in place.
#[must_use]
pub fn inputs(instruction: &InstructionKind) -> Vec<TempId> {
    let values = match instruction {
        InstructionKind::String { .. }
        | InstructionKind::Load { .. }
        | InstructionKind::BorrowLocal { .. }
        | InstructionKind::TakeOwned { .. }
        | InstructionKind::ReadOwned { .. }
        | InstructionKind::DropOwned { .. }
        | InstructionKind::Release { .. } => Vec::new(),
        InstructionKind::Store { value, .. }
        | InstructionKind::LoadRef {
            reference: value, ..
        }
        | InstructionKind::Unary { input: value, .. } => vec![*value],
        InstructionKind::StoreRef { reference, value } => vec![*reference, *value],
        InstructionKind::Binary { left, right, .. } => vec![*left, *right],
        InstructionKind::OwnedVector { args, .. }
        | InstructionKind::OwnedCollection { args, .. }
        | InstructionKind::Call { args, .. } => args.clone(),
    };
    values
        .into_iter()
        .filter_map(|value| match value {
            Value::Temp(id) => Some(id),
            _ => None,
        })
        .collect()
}

/// The tissue of what a slot holds.
///
/// # Panics
///
/// Panics if the slot is reached through something other than a reference. A verified rite has none.
#[must_use]
pub fn slot_tissue(function: &Function, place: OwnerSlot) -> Scalar {
    match place {
        OwnerSlot::Local(id) => function.locals[id.0],
        OwnerSlot::Temp(id) => function.temporaries[id.0],
        OwnerSlot::Through(id) => function.temporaries[id.0]
            .referent()
            .expect("verified reference to an owner"),
    }
}

/// The tissue of a value in a rite.
#[must_use]
pub fn scalar(function: &Function, value: Value) -> Scalar {
    match value {
        Value::Int(_) => Scalar::Int,
        Value::Float(_) => Scalar::Float,
        Value::Char(_) => Scalar::Char,
        Value::Bool(_) => Scalar::Bool,
        Value::Temp(id) => function.temporaries[id.0],
    }
}

/// The blocks a terminator may continue to.
pub fn successors(terminator: &Terminator) -> impl Iterator<Item = BlockId> + '_ {
    let (direct, cases) = match *terminator {
        Terminator::Jump(to) => ([Some(to), None], &[][..]),
        Terminator::Branch { yes, no, .. } => ([Some(yes), Some(no)], &[][..]),
        Terminator::Switch {
            ref cases,
            otherwise,
            ..
        } => ([Some(otherwise), None], cases.as_slice()),
        Terminator::Return(_) | Terminator::Panic(_) | Terminator::Extern => {
            ([None, None], &[][..])
        }
    };
    direct
        .into_iter()
        .flatten()
        .chain(cases.iter().map(|&(_, to)| to))
}
