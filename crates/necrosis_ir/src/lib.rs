//! Typed, backend-independent control flow for verified Necrosis programs.

mod dot;
mod inline;
mod lower;
mod optimize;
mod placement;
mod ranges;
mod text;
mod verify;

use necrosis_diags::Span;
use necrosis_resolve::SymbolId;

pub use lower::lower;
pub use optimize::wrapping as optimize_wrapping;
pub use placement::{Place, Placement};
pub use verify::{definition, inputs, scalar, slot_tissue, successors};

/// A source construct the MIR lowering cannot represent yet.
#[derive(Debug, PartialEq, Eq)]
pub struct LowerError {
    pub span: Span,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar {
    Int,
    Float,
    Char,
    Bool,
    MutIntRef,
    MutFloatRef,
    MutCharRef,
    MutBoolRef,
    MutStrRef,
    MutRecordRef,
    MutCollectionRef(Collection),
    /// The address of a slot that holds a `~` collection.
    MutOwnedRef(Collection),
    Str,
    OwnedStr,
    OwnedInt,
    OwnedFloat,
    OwnedChar,
    OwnedBool,
    OwnedIntVec,
    OwnedStrVec,
    OwnedTypedVec(VectorElement),
    OwnedMap(Option<(HashKey, MapValue)>),
    OwnedSet(Option<HashKey>),
    OwnedQueue(Option<MapValue>),
    OwnedRecord,
    OwnedOption,
    OwnedResult,
    StrVec,
    Vector(VectorElement),
    Result,
    Option,
    Map,
    TypedMap(HashKey, MapValue),
    Set,
    TypedSet(HashKey),
    Queue,
    TypedQueue(MapValue),
    Record,
    /// An aggregate containing stack-backed mutable references.
    LocalRecord,
    /// A native handle to a live integer collection.
    Handle,
    /// Any collection, as what another one holds. Only such an element has this tissue: the
    /// value that comes out of it has the tissue of its own collection.
    Collection,
}

/// The collections a mutable reference can point at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    IntVec,
    StrVec,
    Vector(VectorElement),
    Map(Option<(HashKey, MapValue)>),
    Set(Option<HashKey>),
    Queue(Option<MapValue>),
}

impl Collection {
    const fn from_tissue(tissue: Scalar) -> Option<Self> {
        let collection = match tissue {
            Scalar::Handle => Self::IntVec,
            Scalar::StrVec => Self::StrVec,
            Scalar::Vector(element) => Self::Vector(element),
            Scalar::Map => Self::Map(None),
            Scalar::TypedMap(key, value) => Self::Map(Some((key, value))),
            Scalar::Set => Self::Set(None),
            Scalar::TypedSet(key) => Self::Set(Some(key)),
            Scalar::Queue => Self::Queue(None),
            Scalar::TypedQueue(element) => Self::Queue(Some(element)),
            _ => return None,
        };
        Some(collection)
    }

    #[must_use]
    pub const fn tissue(self) -> Scalar {
        match self {
            Self::IntVec => Scalar::Handle,
            Self::StrVec => Scalar::StrVec,
            Self::Vector(element) => Scalar::Vector(element),
            Self::Map(None) => Scalar::Map,
            Self::Map(Some((key, value))) => Scalar::TypedMap(key, value),
            Self::Set(None) => Scalar::Set,
            Self::Set(Some(key)) => Scalar::TypedSet(key),
            Self::Queue(None) => Scalar::Queue,
            Self::Queue(Some(element)) => Scalar::TypedQueue(element),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashKey {
    Int,
    Bool,
    Char,
    Str,
}

impl HashKey {
    const fn from_tissue(tissue: Scalar) -> Option<Self> {
        match tissue {
            Scalar::Int => Some(Self::Int),
            Scalar::Bool => Some(Self::Bool),
            Scalar::Char => Some(Self::Char),
            Scalar::Str => Some(Self::Str),
            _ => None,
        }
    }

    const fn tissue(self) -> Scalar {
        match self {
            Self::Int => Scalar::Int,
            Self::Bool => Scalar::Bool,
            Self::Char => Scalar::Char,
            Self::Str => Scalar::Str,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapValue {
    Int,
    Str,
    Other(VectorElement),
}

impl MapValue {
    const fn from_tissue(tissue: Scalar) -> Option<Self> {
        let value = match tissue {
            Scalar::Int => Self::Int,
            Scalar::Str => Self::Str,
            Scalar::Bool => Self::Other(VectorElement::Bool),
            Scalar::Float => Self::Other(VectorElement::Float),
            Scalar::Char => Self::Other(VectorElement::Char),
            Scalar::Record => Self::Other(VectorElement::Record),
            Scalar::Option => Self::Other(VectorElement::Option),
            Scalar::Result => Self::Other(VectorElement::Result),
            _ if tissue.is_collection() => Self::Other(VectorElement::Collection),
            _ => return None,
        };
        Some(value)
    }

    const fn tissue(self) -> Scalar {
        match self {
            Self::Int => Scalar::Int,
            Self::Str => Scalar::Str,
            Self::Other(element) => element.tissue(),
        }
    }
}

/// Element tissues for vectors using the typed native operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorElement {
    Bool,
    Float,
    Char,
    Record,
    Option,
    Result,
    /// A vector, a map, a set or a queue.
    Collection,
}

impl VectorElement {
    #[must_use]
    pub const fn tissue(self) -> Scalar {
        match self {
            Self::Bool => Scalar::Bool,
            Self::Float => Scalar::Float,
            Self::Char => Scalar::Char,
            Self::Record => Scalar::Record,
            Self::Option => Scalar::Option,
            Self::Result => Scalar::Result,
            Self::Collection => Scalar::Collection,
        }
    }
}

impl Scalar {
    pub(crate) const fn tracks_borrow_origin(self) -> bool {
        self.referent().is_some() || matches!(self, Self::LocalRecord)
    }

    /// Whether a value is a handle with a reference count. Lexical `~` owners and
    /// borrowed addresses are not counted.
    #[must_use]
    pub const fn is_counted(self) -> bool {
        match self {
            Self::Str
            | Self::StrVec
            | Self::Vector(_)
            | Self::Handle
            | Self::Result
            | Self::Option
            | Self::Map
            | Self::TypedMap(..)
            | Self::Set
            | Self::TypedSet(_)
            | Self::Queue
            | Self::TypedQueue(_)
            | Self::Record
            | Self::LocalRecord
            | Self::Collection => true,
            Self::Int
            | Self::Float
            | Self::Char
            | Self::Bool
            | Self::MutIntRef
            | Self::MutFloatRef
            | Self::MutCharRef
            | Self::MutBoolRef
            | Self::MutStrRef
            | Self::MutRecordRef
            | Self::MutCollectionRef(_)
            | Self::MutOwnedRef(_)
            | Self::OwnedStr
            | Self::OwnedInt
            | Self::OwnedFloat
            | Self::OwnedChar
            | Self::OwnedBool
            | Self::OwnedIntVec
            | Self::OwnedStrVec
            | Self::OwnedTypedVec(_)
            | Self::OwnedMap(_)
            | Self::OwnedSet(_)
            | Self::OwnedQueue(_)
            | Self::OwnedRecord
            | Self::OwnedOption
            | Self::OwnedResult => false,
        }
    }

    #[must_use]
    pub const fn owned_value(self) -> Option<Self> {
        match self {
            Self::OwnedStr => Some(Self::Str),
            Self::OwnedInt => Some(Self::Int),
            Self::OwnedFloat => Some(Self::Float),
            Self::OwnedChar => Some(Self::Char),
            Self::OwnedBool => Some(Self::Bool),
            Self::OwnedIntVec => Some(Self::Handle),
            Self::OwnedStrVec => Some(Self::StrVec),
            Self::OwnedTypedVec(element) => Some(Self::Vector(element)),
            Self::OwnedMap(Some((key, value))) => Some(Self::TypedMap(key, value)),
            Self::OwnedMap(None) => Some(Self::Map),
            Self::OwnedSet(Some(key)) => Some(Self::TypedSet(key)),
            Self::OwnedSet(None) => Some(Self::Set),
            Self::OwnedQueue(Some(element)) => Some(Self::TypedQueue(element)),
            Self::OwnedQueue(None) => Some(Self::Queue),
            Self::OwnedRecord => Some(Self::Record),
            Self::OwnedOption => Some(Self::Option),
            Self::OwnedResult => Some(Self::Result),
            _ => None,
        }
    }

    const fn owned(self) -> Option<Self> {
        match self {
            Self::Str => Some(Self::OwnedStr),
            Self::Int => Some(Self::OwnedInt),
            Self::Float => Some(Self::OwnedFloat),
            Self::Char => Some(Self::OwnedChar),
            Self::Bool => Some(Self::OwnedBool),
            Self::Handle => Some(Self::OwnedIntVec),
            Self::StrVec => Some(Self::OwnedStrVec),
            Self::Vector(element) => Some(Self::OwnedTypedVec(element)),
            Self::TypedMap(key, value) => Some(Self::OwnedMap(Some((key, value)))),
            Self::Map => Some(Self::OwnedMap(None)),
            Self::TypedSet(key) => Some(Self::OwnedSet(Some(key))),
            Self::Set => Some(Self::OwnedSet(None)),
            Self::TypedQueue(element) => Some(Self::OwnedQueue(Some(element))),
            Self::Queue => Some(Self::OwnedQueue(None)),
            Self::Record => Some(Self::OwnedRecord),
            Self::Option => Some(Self::OwnedOption),
            Self::Result => Some(Self::OwnedResult),
            _ => None,
        }
    }

    #[must_use]
    pub const fn vector_element(self) -> Option<Self> {
        match self {
            Self::Handle => Some(Self::Int),
            Self::StrVec => Some(Self::Str),
            Self::Vector(element) => Some(element.tissue()),
            _ => None,
        }
    }

    #[must_use]
    pub const fn referent(self) -> Option<Self> {
        match self {
            Self::MutIntRef => Some(Self::Int),
            Self::MutFloatRef => Some(Self::Float),
            Self::MutCharRef => Some(Self::Char),
            Self::MutBoolRef => Some(Self::Bool),
            Self::MutStrRef => Some(Self::Str),
            Self::MutRecordRef => Some(Self::Record),
            Self::MutCollectionRef(collection) => Some(collection.tissue()),
            Self::MutOwnedRef(collection) => collection.tissue().owned(),
            _ => None,
        }
    }

    const fn mutable_reference(self) -> Option<Self> {
        match self {
            Self::Int => Some(Self::MutIntRef),
            Self::Float => Some(Self::MutFloatRef),
            Self::Char => Some(Self::MutCharRef),
            Self::Bool => Some(Self::MutBoolRef),
            Self::Str => Some(Self::MutStrRef),
            Self::Record => Some(Self::MutRecordRef),
            _ => {
                if let Some(collection) = Collection::from_tissue(self) {
                    return Some(Self::MutCollectionRef(collection));
                }
                let Some(value) = self.owned_value() else {
                    return None;
                };
                match Collection::from_tissue(value) {
                    Some(collection) => Some(Self::MutOwnedRef(collection)),
                    None => None,
                }
            }
        }
    }

    const fn queue(element: Scalar) -> Option<Self> {
        match MapValue::from_tissue(element) {
            Some(MapValue::Int) => Some(Self::Queue),
            Some(element) => Some(Self::TypedQueue(element)),
            None => None,
        }
    }

    #[must_use]
    pub const fn queue_tissue(self) -> Option<Self> {
        match self {
            Self::Queue => Some(Self::Int),
            Self::TypedQueue(element) => Some(element.tissue()),
            _ => None,
        }
    }

    const fn set(key: Scalar) -> Option<Self> {
        match HashKey::from_tissue(key) {
            Some(HashKey::Int) => Some(Self::Set),
            Some(key) => Some(Self::TypedSet(key)),
            None => None,
        }
    }

    #[must_use]
    pub const fn set_tissue(self) -> Option<Self> {
        match self {
            Self::Set => Some(Self::Int),
            Self::TypedSet(key) => Some(key.tissue()),
            _ => None,
        }
    }

    const fn map(key: Scalar, value: Scalar) -> Option<Self> {
        match (HashKey::from_tissue(key), MapValue::from_tissue(value)) {
            (Some(HashKey::Str), Some(MapValue::Int)) => Some(Self::Map),
            (Some(key), Some(value)) => Some(Self::TypedMap(key, value)),
            _ => None,
        }
    }

    #[must_use]
    pub const fn map_tissues(self) -> Option<(Self, Self)> {
        match self {
            Self::Map => Some((Self::Str, Self::Int)),
            Self::TypedMap(key, value) => Some((key.tissue(), value.tissue())),
            _ => None,
        }
    }

    /// Whether this is a vector, a map, a set or a queue that no `~` owns.
    #[must_use]
    pub const fn is_collection(self) -> bool {
        matches!(self, Self::Collection) || Collection::from_tissue(self).is_some()
    }

    /// Whether a value of this tissue can be what a collection of `element` holds.
    pub(crate) fn is_held_as(self, element: Self) -> bool {
        self == element || element == Self::Collection && self.is_collection()
    }

    #[must_use]
    pub const fn is_native_payload(self) -> bool {
        self.is_collection()
            || matches!(
                self,
                Self::Int
                    | Self::Float
                    | Self::Char
                    | Self::Bool
                    | Self::Str
                    | Self::Record
                    | Self::Option
                    | Self::Result
            )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TempId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Int(i64),
    /// IEEE 754 binary64 bits, including signed zero and NaN payloads.
    Float(u64),
    Char(char),
    Bool(bool),
    Temp(TempId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binary {
    // Signed arithmetic follows the debug overflow and release wrapping
    // policy when lowered to a native backend.
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    // Integers only. A shift uses the low six bits of its right operand.
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    Neg,
    Not,
    /// The float nearest to an integer.
    ToFloat,
    /// A float without its fraction, or the nearest integer there is. No number gives zero.
    ToInt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intrinsic {
    Println,
    Eprintln,
    Print,
    StrConcat,
    StrUppercase,
    StrLen,
    StrTrim,
    StrSlice,
    StrParse,
    StrSplit,
    StrByteAt,
    StrFromBytes,
    Display,
    FormatJoin,
    ResultOk,
    ResultOkStr,
    ResultErr,
    ResultIsOk,
    ResultInt,
    ResultPayload,
    ResultStr,
    ResultError,
    ReadToString,
    ReadLine,
    ReadAll,
    Args,
    OwnStr,
    OwnVector,
    OwnCollection,
    OwnAggregate,
    OwnBits,
    Write,
    WriteBytes,
    ReadBytes,
    AssertEq,
    VecNew,
    StrVecNew,
    StrVecPush,
    StrVecGet,
    StrVecPop,
    StrVecLen,
    StrVecIndex,
    StrVecSet,
    TypedVecNew,
    TypedVecPush,
    TypedVecGet,
    TypedVecPop,
    TypedVecLen,
    TypedVecIndex,
    TypedVecSet,
    RecordNew,
    RecordSet,
    RecordGet,
    VecPush,
    VecGet,
    VecPop,
    VecSet,
    MapNew,
    MapInsert,
    MapGet,
    MapLen,
    SetNew,
    SetInsert,
    SetContains,
    SetLen,
    QueueNew,
    QueuePush,
    QueuePop,
    QueuePeek,
    QueueLen,
    OptionSome,
    OptionNone,
    OptionIsSome,
    OptionInt,
    OptionPayload,
    Len,
    Index,
    /// Reads an element that is not counted. The index is in range.
    VecRead,
    /// Writes an element that is not counted. The index is in range.
    VecWrite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callee {
    Rite(SymbolId),
    Intrinsic(Intrinsic),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub functions: Vec<Function>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub c_export: bool,
    pub symbol: SymbolId,
    pub span: Span,
    /// The first `parameters` local slots are initialized by the caller.
    pub parameters: usize,
    pub locals: Vec<Scalar>,
    pub temporaries: Vec<Scalar>,
    pub return_type: Option<Scalar>,
    /// Block zero is the entry point.
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub instructions: Vec<Instruction>,
    pub terminator: Terminator,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instruction {
    pub span: Span,
    pub kind: InstructionKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstructionKind {
    String {
        out: TempId,
        value: String,
    },
    Load {
        out: TempId,
        local: LocalId,
    },
    Store {
        local: LocalId,
        value: Value,
    },
    /// Borrow an initialized slot in the current native frame.
    BorrowLocal {
        out: TempId,
        local: LocalId,
    },
    LoadRef {
        out: TempId,
        reference: Value,
    },
    StoreRef {
        reference: Value,
        value: Value,
    },
    TakeOwned {
        out: TempId,
        local: LocalId,
    },
    ReadOwned {
        out: TempId,
        place: OwnerSlot,
    },
    DropOwned {
        place: OwnerSlot,
    },
    /// Give up a counted value whose scope has ended. The slot stays empty
    /// until it is stored to again.
    Release {
        local: LocalId,
    },
    OwnedVector {
        out: Option<TempId>,
        place: OwnerSlot,
        op: VectorOperation,
        args: Vec<Value>,
    },
    OwnedCollection {
        out: Option<TempId>,
        place: OwnerSlot,
        op: Intrinsic,
        args: Vec<Value>,
    },
    Unary {
        out: TempId,
        op: Unary,
        input: Value,
    },
    Binary {
        out: TempId,
        op: Binary,
        left: Value,
        right: Value,
    },
    Call {
        out: Option<TempId>,
        callee: Callee,
        args: Vec<Value>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerSlot {
    Local(LocalId),
    Temp(TempId),
    /// The owner in the slot a mutable reference points at.
    Through(TempId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorOperation {
    Len,
    Index,
    Get,
    Push,
    Pop,
    Set,
}

impl VectorOperation {
    /// The tissues of the operands and of the result.
    #[must_use]
    pub fn signature(self, element: Scalar) -> (Vec<Scalar>, Option<Scalar>) {
        match self {
            Self::Len => (vec![], Some(Scalar::Int)),
            Self::Index => (vec![Scalar::Int], Some(element)),
            Self::Get => (vec![Scalar::Int], Some(Scalar::Option)),
            Self::Push => (vec![element], None),
            Self::Pop => (vec![], Some(Scalar::Option)),
            Self::Set => (vec![Scalar::Int, element], None),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Terminator {
    Jump(BlockId),
    Branch {
        condition: Value,
        yes: BlockId,
        no: BlockId,
    },
    Switch {
        input: Value,
        cases: Vec<(i64, BlockId)>,
        otherwise: BlockId,
    },
    Return(Option<Value>),
    Panic(Value),
    /// An external C declaration with a signature and no executable body.
    Extern,
}

/// A malformed MIR operation and the source region it came from.
#[derive(Debug, PartialEq, Eq)]
pub struct VerifyError {
    pub symbol: SymbolId,
    pub block: Option<BlockId>,
    pub span: Span,
    pub message: String,
}

/// A failure to read or verify textual MIR.
#[derive(Debug, PartialEq, Eq)]
pub enum TextError {
    Syntax { line: usize, message: String },
    Invalid(VerifyError),
}

/// Whether a generated C wrapper can expose this source name safely.
#[must_use]
pub fn valid_c_export_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
        && bytes.all(|byte| byte == b'_' || byte.is_ascii_alphanumeric())
        && name != "main"
        && !name.starts_with("necrosis_")
        && !runtime_symbol(name)
}

fn runtime_symbol(name: &str) -> bool {
    // Includes libc entry points used by both runtimes and by the C optimizer.
    name.starts_with('_')
        || matches!(
            name,
            "atexit"
                | "calloc"
                | "clearerr"
                | "close"
                | "creat"
                | "exit"
                | "fclose"
                | "ferror"
                | "fopen"
                | "fmod"
                | "fprintf"
                | "fputc"
                | "fputs"
                | "fread"
                | "free"
                | "fwrite"
                | "getchar"
                | "getenv"
                | "isatty"
                | "malloc"
                | "memchr"
                | "memcmp"
                | "memcpy"
                | "memmove"
                | "memset"
                | "open"
                | "printf"
                | "putc"
                | "putchar"
                | "puts"
                | "read"
                | "realloc"
                | "snprintf"
                | "stderr"
                | "stdin"
                | "stdout"
                | "strerror"
                | "strlen"
                | "write"
        )
}
