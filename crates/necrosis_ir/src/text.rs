//! Versioned textual form of scalar MIR.

mod read;
mod write;

use std::fmt;

use crate::{Binary, Intrinsic, TextError, Unary, VectorOperation};

const HEADER: &str = "mir 1";
const BINARY: &[(&str, Binary)] = &[
    ("add", Binary::Add),
    ("sub", Binary::Sub),
    ("mul", Binary::Mul),
    ("div", Binary::Div),
    ("rem", Binary::Rem),
    ("eq", Binary::Eq),
    ("ne", Binary::Ne),
    ("lt", Binary::Lt),
    ("le", Binary::Le),
    ("gt", Binary::Gt),
    ("ge", Binary::Ge),
    ("and", Binary::BitAnd),
    ("or", Binary::BitOr),
    ("xor", Binary::BitXor),
    ("shl", Binary::Shl),
    ("shr", Binary::Shr),
];
const UNARY: &[(&str, Unary)] = &[
    ("neg", Unary::Neg),
    ("not", Unary::Not),
    ("to_float", Unary::ToFloat),
    ("to_int", Unary::ToInt),
];
const INTRINSICS: &[(&str, Intrinsic)] = &[
    ("println", Intrinsic::Println),
    ("eprintln", Intrinsic::Eprintln),
    ("print", Intrinsic::Print),
    ("str_concat", Intrinsic::StrConcat),
    ("str_uppercase", Intrinsic::StrUppercase),
    ("str_len", Intrinsic::StrLen),
    ("str_trim", Intrinsic::StrTrim),
    ("str_slice", Intrinsic::StrSlice),
    ("str_parse", Intrinsic::StrParse),
    ("str_split", Intrinsic::StrSplit),
    ("str_byte_at", Intrinsic::StrByteAt),
    ("str_from_bytes", Intrinsic::StrFromBytes),
    ("display", Intrinsic::Display),
    ("format_join", Intrinsic::FormatJoin),
    ("result_ok", Intrinsic::ResultOk),
    ("result_ok_str", Intrinsic::ResultOkStr),
    ("result_err", Intrinsic::ResultErr),
    ("result_is_ok", Intrinsic::ResultIsOk),
    ("result_int", Intrinsic::ResultInt),
    ("result_payload", Intrinsic::ResultPayload),
    ("result_str", Intrinsic::ResultStr),
    ("result_error", Intrinsic::ResultError),
    ("read_to_string", Intrinsic::ReadToString),
    ("read_line", Intrinsic::ReadLine),
    ("read_all", Intrinsic::ReadAll),
    ("args", Intrinsic::Args),
    ("own_str", Intrinsic::OwnStr),
    ("own_vector", Intrinsic::OwnVector),
    ("own_collection", Intrinsic::OwnCollection),
    ("own_aggregate", Intrinsic::OwnAggregate),
    ("own_bits", Intrinsic::OwnBits),
    ("write", Intrinsic::Write),
    ("write_bytes", Intrinsic::WriteBytes),
    ("read_bytes", Intrinsic::ReadBytes),
    ("assert_eq", Intrinsic::AssertEq),
    ("vec_new", Intrinsic::VecNew),
    ("str_vec_new", Intrinsic::StrVecNew),
    ("str_vec_push", Intrinsic::StrVecPush),
    ("str_vec_get", Intrinsic::StrVecGet),
    ("str_vec_pop", Intrinsic::StrVecPop),
    ("str_vec_len", Intrinsic::StrVecLen),
    ("str_vec_index", Intrinsic::StrVecIndex),
    ("str_vec_set", Intrinsic::StrVecSet),
    ("typed_vec_new", Intrinsic::TypedVecNew),
    ("typed_vec_push", Intrinsic::TypedVecPush),
    ("typed_vec_get", Intrinsic::TypedVecGet),
    ("typed_vec_pop", Intrinsic::TypedVecPop),
    ("typed_vec_len", Intrinsic::TypedVecLen),
    ("typed_vec_index", Intrinsic::TypedVecIndex),
    ("typed_vec_set", Intrinsic::TypedVecSet),
    ("record_new", Intrinsic::RecordNew),
    ("record_set", Intrinsic::RecordSet),
    ("record_get", Intrinsic::RecordGet),
    ("vec_push", Intrinsic::VecPush),
    ("vec_get", Intrinsic::VecGet),
    ("vec_pop", Intrinsic::VecPop),
    ("vec_set", Intrinsic::VecSet),
    ("map_new", Intrinsic::MapNew),
    ("map_insert", Intrinsic::MapInsert),
    ("map_get", Intrinsic::MapGet),
    ("map_len", Intrinsic::MapLen),
    ("set_new", Intrinsic::SetNew),
    ("set_insert", Intrinsic::SetInsert),
    ("set_contains", Intrinsic::SetContains),
    ("set_len", Intrinsic::SetLen),
    ("queue_new", Intrinsic::QueueNew),
    ("queue_push", Intrinsic::QueuePush),
    ("queue_pop", Intrinsic::QueuePop),
    ("queue_peek", Intrinsic::QueuePeek),
    ("queue_len", Intrinsic::QueueLen),
    ("option_some", Intrinsic::OptionSome),
    ("option_none", Intrinsic::OptionNone),
    ("option_is_some", Intrinsic::OptionIsSome),
    ("option_int", Intrinsic::OptionInt),
    ("option_payload", Intrinsic::OptionPayload),
    ("len", Intrinsic::Len),
    ("index", Intrinsic::Index),
    ("vec_read", Intrinsic::VecRead),
    ("vec_write", Intrinsic::VecWrite),
];

const VECTORS: &[(&str, VectorOperation)] = &[
    ("len", VectorOperation::Len),
    ("index", VectorOperation::Index),
    ("get", VectorOperation::Get),
    ("push", VectorOperation::Push),
    ("pop", VectorOperation::Pop),
    ("set", VectorOperation::Set),
];

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { line, message } => write!(f, "MIR text line {line}: {message}"),
            Self::Invalid(error) => {
                write!(
                    f,
                    "invalid MIR in rite @{}: {}",
                    error.symbol.0, error.message
                )
            }
        }
    }
}

impl std::error::Error for TextError {}
