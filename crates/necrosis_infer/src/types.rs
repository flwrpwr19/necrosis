use necrosis_resolve::{Resolved, SymbolId};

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
    /// A tuple of these components. The empty tuple, `()`, is `void`.
    #[must_use]
    pub fn tuple(items: Vec<Self>) -> Self {
        if items.is_empty() {
            Self::Void
        } else {
            Self::Tuple(items)
        }
    }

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

impl Ty {
    /// Display named types using the declarations from this resolution.
    #[must_use]

    pub fn display_in<'a>(&'a self, resolved: &'a Resolved) -> impl std::fmt::Display + 'a {
        TypeDisplay {
            ty: self,
            resolved: Some(resolved),
        }
    }
}

impl std::fmt::Display for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        TypeDisplay {
            ty: self,
            resolved: None,
        }
        .fmt(f)
    }
}

struct TypeDisplay<'a> {
    ty: &'a Ty,
    resolved: Option<&'a Resolved>,
}

impl<'a> TypeDisplay<'a> {
    fn child(&self, ty: &'a Ty) -> Self {
        Self {
            ty,
            resolved: self.resolved,
        }
    }

    fn list(&self, f: &mut std::fmt::Formatter<'_>, types: &'a [Ty]) -> std::fmt::Result {
        for (index, ty) in types.iter().enumerate() {
            if index != 0 {
                f.write_str(", ")?;
            }
            write!(f, "{}", self.child(ty))?;
        }
        Ok(())
    }
}

impl std::fmt::Display for TypeDisplay<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.ty {
            Ty::Var(var) => write!(f, "?{}", var.0),
            Ty::Parameter { name, .. } => f.write_str(name),
            Ty::Projection { receiver, name, .. } => write!(f, "{}::{name}", self.child(receiver)),
            Ty::Int => f.write_str("int"),
            Ty::Float => f.write_str("float"),
            Ty::Bool => f.write_str("bool"),
            Ty::Char => f.write_str("char"),
            Ty::Str => f.write_str("str"),
            Ty::Void => f.write_str("void"),
            Ty::Never => f.write_str("never"),
            Ty::Color => f.write_str("color"),
            Ty::Length => f.write_str("length"),
            Ty::Duration => f.write_str("duration"),
            Ty::TextStyle => f.write_str("text_style"),
            Ty::Surface => f.write_str("surface"),
            Ty::Tuple(items) => {
                f.write_str("(")?;
                self.list(f, items)?;
                if items.len() == 1 {
                    f.write_str(",")?;
                }
                f.write_str(")")
            }
            Ty::Array(inner, len) => write!(f, "[{}; {len}]", self.child(inner)),
            Ty::Slice(inner) => write!(f, "[{}]", self.child(inner)),
            Ty::Vec(inner) => write!(f, "Vec[{}]", self.child(inner)),
            Ty::Map(key, value) => write!(f, "Map[{}, {}]", self.child(key), self.child(value)),
            Ty::Set(inner) => write!(f, "Set[{}]", self.child(inner)),
            Ty::Queue(inner) => write!(f, "Queue[{}]", self.child(inner)),
            Ty::Range(inner) => write!(f, "range[{}]", self.child(inner)),
            Ty::Pulse(inner) => write!(f, "pulse[{}]", self.child(inner)),
            Ty::Option(inner) => write!(f, "Option[{}]", self.child(inner)),
            Ty::Result(ok, error) => write!(f, "Result[{}, {}]", self.child(ok), self.child(error)),
            Ty::Owned(inner) => write!(f, "~{}", self.child(inner)),
            Ty::Ref { mutable, inner } => {
                write!(
                    f,
                    "&{}{}",
                    if *mutable { "mut " } else { "" },
                    self.child(inner)
                )
            }
            Ty::Function(params, ret) => {
                f.write_str("fn(")?;
                self.list(f, params)?;
                write!(f, ") -> {}", self.child(ret))
            }
            Ty::Named(id, args) => {
                if let Some(definition) = self
                    .resolved
                    .and_then(|resolved| resolved.definitions.get(id.0))
                {
                    f.write_str(&definition.name)?;
                } else {
                    write!(f, "tissue #{}", id.0)?;
                }
                if args.is_empty() {
                    return Ok(());
                }
                f.write_str("[")?;
                self.list(f, args)?;
                f.write_str("]")
            }
        }
    }
}
