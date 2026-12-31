use std::fmt;

use necrosis_diags::Span;

use super::{BINARY, HEADER, INTRINSICS, UNARY, VECTORS};
use crate::{Callee, Function, InstructionKind, OwnerSlot, Program, Scalar, Terminator, Value};

impl fmt::Display for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{HEADER}")?;
        for function in &self.functions {
            write!(f, "{function}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let result = Tissue(self.return_type);
        writeln!(
            f,
            "rite {} {} {result} {}{}",
            self.symbol.0,
            self.parameters,
            Origin(self.span),
            if self.c_export { " c_export" } else { "" }
        )?;
        write!(f, "name ")?;
        for ch in self.name.chars() {
            match ch {
                '\\' => write!(f, "\\\\")?,
                '\r' => write!(f, "\\r")?,
                '\n' => write!(f, "\\n")?,
                ch => write!(f, "{ch}")?,
            }
        }
        writeln!(f)?;
        types(f, "locals", &self.locals)?;
        types(f, "temps", &self.temporaries)?;
        for block in &self.blocks {
            writeln!(f, "block")?;
            for instruction in &block.instructions {
                write!(f, "  at {} ", Origin(instruction.span))?;
                write_instruction(f, &instruction.kind)?;
            }
            write_terminator(f, &block.terminator)?;
        }
        writeln!(f, "end")
    }
}

impl fmt::Display for Scalar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Tissue(Some(*self)).fmt(f)
    }
}

struct Tissue(Option<Scalar>);

impl fmt::Display for Tissue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(ty) = self.0 else {
            return f.write_str("void");
        };
        let name = match ty {
            Scalar::Float => "float",
            Scalar::MutFloatRef => "mut_float_ref",
            Scalar::OwnedFloat => "owned_float",
            Scalar::Vector(crate::VectorElement::Float) => "float_vec",
            Scalar::OwnedTypedVec(crate::VectorElement::Float) => "owned_float_vec",
            Scalar::Char => "char",
            Scalar::MutCharRef => "mut_char_ref",
            Scalar::OwnedChar => "owned_char",
            Scalar::Vector(crate::VectorElement::Char) => "char_vec",
            Scalar::OwnedTypedVec(crate::VectorElement::Char) => "owned_char_vec",
            Scalar::Int => "int",
            Scalar::Bool => "bool",
            Scalar::MutIntRef => "mut_int_ref",
            Scalar::MutBoolRef => "mut_bool_ref",
            Scalar::MutStrRef => "mut_str_ref",
            Scalar::MutRecordRef => "mut_record_ref",
            Scalar::MutCollectionRef(_) | Scalar::MutOwnedRef(_) => {
                return write!(f, "mut_ref:{}", Tissue(ty.referent()));
            }
            Scalar::Str => "str",
            Scalar::OwnedStr => "owned_str",
            Scalar::OwnedInt => "owned_int",
            Scalar::OwnedBool => "owned_bool",
            Scalar::OwnedRecord => "owned_record",
            Scalar::OwnedOption => "owned_option",
            Scalar::OwnedResult => "owned_result",
            Scalar::OwnedIntVec => "owned_vec",
            Scalar::OwnedStrVec => "owned_str_vec",
            Scalar::OwnedTypedVec(crate::VectorElement::Bool) => "owned_bool_vec",
            Scalar::OwnedTypedVec(crate::VectorElement::Record) => "owned_record_vec",
            Scalar::OwnedTypedVec(crate::VectorElement::Option) => "owned_option_vec",
            Scalar::OwnedTypedVec(crate::VectorElement::Result) => "owned_result_vec",
            Scalar::OwnedMap(_) | Scalar::OwnedSet(_) | Scalar::OwnedQueue(_) => {
                return write!(f, "owned:{}", Tissue(ty.owned_value()));
            }
            Scalar::StrVec => "str_vec",
            Scalar::Vector(crate::VectorElement::Bool) => "bool_vec",
            Scalar::Vector(crate::VectorElement::Record) => "record_vec",
            Scalar::Vector(crate::VectorElement::Option) => "option_vec",
            Scalar::Vector(crate::VectorElement::Result) => "result_vec",
            Scalar::Vector(crate::VectorElement::Collection) => "collection_vec",
            Scalar::OwnedTypedVec(crate::VectorElement::Collection) => "owned_collection_vec",
            Scalar::Collection => "collection",
            Scalar::Result => "result",
            Scalar::Option => "option",
            Scalar::Map => "map",
            Scalar::TypedMap(key, value) => {
                return write!(
                    f,
                    "map:{}:{}",
                    Tissue(Some(key.tissue())),
                    Tissue(Some(value.tissue()))
                );
            }
            Scalar::Set => "set",
            Scalar::TypedSet(key) => return write!(f, "set:{}", Tissue(Some(key.tissue()))),
            Scalar::Queue => "queue",
            Scalar::TypedQueue(element) => {
                return write!(f, "queue:{}", Tissue(Some(element.tissue())));
            }
            Scalar::Handle => "handle",
            Scalar::Record => "record",
            Scalar::LocalRecord => "local_record",
        };
        f.write_str(name)
    }
}

fn types(f: &mut fmt::Formatter<'_>, name: &str, types: &[Scalar]) -> fmt::Result {
    write!(f, "{name}")?;
    for &ty in types {
        write!(f, " {}", Tissue(Some(ty)))?;
    }
    writeln!(f)
}

fn operation<T: Copy + PartialEq>(table: &[(&'static str, T)], value: T) -> &'static str {
    table
        .iter()
        .find(|(_, op)| *op == value)
        .expect("every operation has a text spelling")
        .0
}

struct Owner(OwnerSlot);

impl fmt::Display for Owner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            OwnerSlot::Local(id) => write!(f, "{}", id.0),
            OwnerSlot::Temp(id) => write!(f, "%{}", id.0),
            OwnerSlot::Through(id) => write!(f, "*%{}", id.0),
        }
    }
}

fn write_instruction(f: &mut fmt::Formatter<'_>, kind: &InstructionKind) -> fmt::Result {
    match kind {
        InstructionKind::String { out, value } => {
            write!(f, "string {} -", out.0)?;
            for byte in value.bytes() {
                write!(f, "{byte:02x}")?;
            }
            writeln!(f)
        }
        InstructionKind::Load { out, local } => writeln!(f, "load {} {}", out.0, local.0),
        InstructionKind::Store { local, value } => {
            writeln!(f, "store {} {}", local.0, Operand(*value))
        }
        InstructionKind::BorrowLocal { out, local } => {
            writeln!(f, "borrow_local {} {}", out.0, local.0)
        }
        InstructionKind::LoadRef { out, reference } => {
            writeln!(f, "load_ref {} {}", out.0, Operand(*reference))
        }
        InstructionKind::StoreRef { reference, value } => {
            writeln!(f, "store_ref {} {}", Operand(*reference), Operand(*value))
        }
        InstructionKind::TakeOwned { out, local } => {
            writeln!(f, "take_owned {} {}", out.0, local.0)
        }
        InstructionKind::ReadOwned { out, place } => {
            writeln!(f, "read_owned {} {}", out.0, Owner(*place))
        }
        InstructionKind::DropOwned { place } => writeln!(f, "drop_owned {}", Owner(*place)),
        InstructionKind::Release { local } => writeln!(f, "release {}", local.0),
        InstructionKind::OwnedCollection {
            out,
            place,
            op,
            args,
        } => {
            write!(f, "owned_collection ")?;
            match out {
                Some(id) => write!(f, "{}", id.0)?,
                None => write!(f, "_")?,
            }
            write!(f, " {} {}", Owner(*place), operation(INTRINSICS, *op))?;
            for &arg in args {
                write!(f, " {}", Operand(arg))?;
            }
            writeln!(f)
        }
        InstructionKind::OwnedVector {
            out,
            place,
            op,
            args,
        } => {
            write!(f, "owned_vec ")?;
            match out {
                Some(id) => write!(f, "{}", id.0)?,
                None => write!(f, "_")?,
            }
            write!(f, " {} {}", Owner(*place), operation(VECTORS, *op))?;
            if args.is_empty() {
                write!(f, " _")?;
            }
            for &arg in args {
                write!(f, " {}", Operand(arg))?;
            }
            writeln!(f)
        }
        InstructionKind::Unary { out, op, input } => {
            writeln!(f, "{} {} {}", operation(UNARY, *op), out.0, Operand(*input))
        }
        InstructionKind::Binary {
            out,
            op,
            left,
            right,
        } => {
            writeln!(
                f,
                "{} {} {} {}",
                operation(BINARY, *op),
                out.0,
                Operand(*left),
                Operand(*right)
            )
        }
        InstructionKind::Call { out, callee, args } => {
            match out {
                Some(out) => write!(f, "call {} ", out.0)?,
                None => write!(f, "call _ ")?,
            }
            match callee {
                Callee::Rite(symbol) => write!(f, "@{}", symbol.0)?,
                Callee::Intrinsic(intrinsic) => write!(f, "{}", operation(INTRINSICS, *intrinsic))?,
            }
            for &arg in args {
                write!(f, " {}", Operand(arg))?;
            }
            writeln!(f)
        }
    }
}

fn write_terminator(f: &mut fmt::Formatter<'_>, terminator: &Terminator) -> fmt::Result {
    match *terminator {
        Terminator::Jump(target) => writeln!(f, "  jump {}", target.0),
        Terminator::Branch { condition, yes, no } => {
            writeln!(f, "  branch {} {} {}", Operand(condition), yes.0, no.0)
        }
        Terminator::Switch {
            input,
            ref cases,
            otherwise,
        } => {
            write!(f, "  switch {} {}", Operand(input), otherwise.0)?;
            for &(key, target) in cases {
                write!(f, " {key} {}", target.0)?;
            }
            writeln!(f)
        }
        Terminator::Return(Some(value)) => writeln!(f, "  return {}", Operand(value)),
        Terminator::Return(None) => writeln!(f, "  return"),
        Terminator::Extern => writeln!(f, "  extern"),
        Terminator::Panic(message) => writeln!(f, "  panic {}", Operand(message)),
    }
}

struct Origin(Span);
impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.0.file.0, self.0.start, self.0.end)
    }
}

struct Operand(Value);
impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Value::Int(value) => write!(f, "{value}"),
            Value::Float(bits) => write!(f, "f64:{bits:016x}"),
            Value::Char(value) => write!(f, "char:{:x}", u32::from(value)),
            Value::Bool(value) => write!(f, "{value}"),
            Value::Temp(id) => write!(f, "%{}", id.0),
        }
    }
}
