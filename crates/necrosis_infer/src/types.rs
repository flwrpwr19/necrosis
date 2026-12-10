use necrosis_resolve::SymbolId;

/// An inference variable allocated by one solver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Var(pub(crate) usize);

/// The compiler's type representation shared by application and UI code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    Var(Var),
    /// A rigid parameter belonging to a declared generic rite.
    Parameter {
        owner: SymbolId,
        name: String,
    },
    /// An associated tissue selected by a receiver's graft bound.
    Projection {
        graft: SymbolId,
        receiver: Box<Self>,
        args: Box<[Self]>,
        name: Box<str>,
    },
    Int,
    Float,
    Bool,
    Char,
    Str,
    Void,
    Never,
    Color,
    Length,
    Duration,
    TextStyle,
    Surface,
    Tuple(Vec<Self>),
    Array(Box<Self>, u64),
    Slice(Box<Self>),
    Vec(Box<Self>),
    Map(Box<Self>, Box<Self>),
    Set(Box<Self>),
    Queue(Box<Self>),
    Range(Box<Self>),
    Pulse(Box<Self>),
    Option(Box<Self>),
    Result(Box<Self>, Box<Self>),
    Owned(Box<Self>),
    Ref {
        mutable: bool,
        inner: Box<Self>,
    },
    Function(Vec<Self>, Box<Self>),
    Named(SymbolId, Vec<Self>),
}

impl Ty {
    /// Immediate component types in declaration order.
    pub fn children(&self) -> impl Iterator<Item = &Self> {
        let first = if let Self::Result(ok, _)
        | Self::Map(ok, _)
        | Self::Projection { receiver: ok, .. } = self
        {
            Some(ok.as_ref())
        } else {
            None
        };
        let (items, tail): (&[Self], Option<&Self>) = match self {
            Self::Tuple(items) | Self::Named(_, items) => (items, None),
            Self::Projection { args, .. } => (args, None),
            Self::Function(params, ret) => (params, Some(ret)),
            Self::Array(inner, _)
            | Self::Slice(inner)
            | Self::Vec(inner)
            | Self::Map(_, inner)
            | Self::Set(inner)
            | Self::Queue(inner)
            | Self::Range(inner)
            | Self::Option(inner)
            | Self::Pulse(inner)
            | Self::Owned(inner)
            | Self::Ref { inner, .. } => (&[], Some(inner)),
            Self::Result(_, error) => (&[], Some(error)),
            _ => (&[], None),
        };
        first.into_iter().chain(items).chain(tail)
    }

    /// Transform each immediate component while preserving the type constructor.
    #[must_use]
    pub fn map_children(&self, mut map: impl FnMut(&Self) -> Self) -> Self {
        match self {
            Self::Tuple(items) => Self::Tuple(items.iter().map(map).collect()),
            Self::Named(id, items) => Self::Named(*id, items.iter().map(map).collect()),
            Self::Projection {
                graft,
                receiver,
                args,
                name,
            } => Self::Projection {
                graft: *graft,
                receiver: Box::new(map(receiver)),
                args: args.iter().map(map).collect(),
                name: name.clone(),
            },
            Self::Function(params, ret) => {
                Self::Function(params.iter().map(&mut map).collect(), Box::new(map(ret)))
            }
            Self::Array(inner, size) => Self::Array(Box::new(map(inner)), *size),
            Self::Slice(inner) => Self::Slice(Box::new(map(inner))),
            Self::Vec(inner) => Self::Vec(Box::new(map(inner))),
            Self::Map(key, value) => Self::Map(Box::new(map(key)), Box::new(map(value))),
            Self::Set(inner) => Self::Set(Box::new(map(inner))),
            Self::Queue(inner) => Self::Queue(Box::new(map(inner))),
            Self::Range(inner) => Self::Range(Box::new(map(inner))),
            Self::Pulse(inner) => Self::Pulse(Box::new(map(inner))),
            Self::Option(inner) => Self::Option(Box::new(map(inner))),
            Self::Result(ok, error) => Self::Result(Box::new(map(ok)), Box::new(map(error))),
            Self::Owned(inner) => Self::Owned(Box::new(map(inner))),
            Self::Ref { inner, mutable } => Self::Ref {
                inner: Box::new(map(inner)),
                mutable: *mutable,
            },
            leaf => leaf.clone(),
        }
    }
}

impl std::fmt::Display for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Var(var) => write!(f, "?{}", var.0),
            Self::Parameter { name, .. } => f.write_str(name),
            Self::Projection { receiver, name, .. } => write!(f, "{receiver}::{name}"),
            Self::Int => f.write_str("int"),
            Self::Float => f.write_str("float"),
            Self::Bool => f.write_str("bool"),
            Self::Char => f.write_str("char"),
            Self::Str => f.write_str("str"),
            Self::Void => f.write_str("void"),
            Self::Never => f.write_str("never"),
            Self::Color => f.write_str("color"),
            Self::Length => f.write_str("length"),
            Self::Duration => f.write_str("duration"),
            Self::TextStyle => f.write_str("text_style"),
            Self::Surface => f.write_str("surface"),
            Self::Tuple(items) => {
                f.write_str("(")?;
                display_types(f, items)?;
                if items.len() == 1 {
                    f.write_str(",")?;
                }
                f.write_str(")")
            }
            Self::Array(inner, len) => write!(f, "[{inner}; {len}]"),
            Self::Slice(inner) => write!(f, "[{inner}]"),
            Self::Vec(inner) => write!(f, "Vec[{inner}]"),
            Self::Map(key, value) => write!(f, "Map[{key}, {value}]"),
            Self::Set(inner) => write!(f, "Set[{inner}]"),
            Self::Queue(inner) => write!(f, "Queue[{inner}]"),
            Self::Range(inner) => write!(f, "range[{inner}]"),
            Self::Pulse(inner) => write!(f, "pulse[{inner}]"),
            Self::Option(inner) => write!(f, "Option[{inner}]"),
            Self::Result(ok, error) => write!(f, "Result[{ok}, {error}]"),
            Self::Owned(inner) => write!(f, "~{inner}"),
            Self::Ref { mutable, inner } => {
                write!(f, "&{}{inner}", if *mutable { "mut " } else { "" })
            }
            Self::Function(params, ret) => {
                f.write_str("fn(")?;
                display_types(f, params)?;
                write!(f, ") -> {ret}")
            }
            Self::Named(id, args) => {
                write!(f, "tissue #{}", id.0)?;
                if args.is_empty() {
                    return Ok(());
                }
                f.write_str("[")?;
                display_types(f, args)?;
                f.write_str("]")
            }
        }
    }
}

fn display_types(f: &mut std::fmt::Formatter<'_>, types: &[Ty]) -> std::fmt::Result {
    for (index, ty) in types.iter().enumerate() {
        if index != 0 {
            f.write_str(", ")?;
        }
        write!(f, "{ty}")?;
    }
    Ok(())
}
