//! The Necrosis AST: the shape a valid `.nc` tome parses into.
//!
//! The tree follows the grammar in spec §15, extended where the §14 example
//! programs use constructs the EBNF omits (closures in element arguments,
//! postfix `?`, `else if` chains). Every declaration carries the byte span
//! the parser found it at; expressions stay span-free and the parser keeps
//! the span alongside during recovery.
//!
//! Literal payloads are already decoded here: `Str` is unquoted and
//! unescaped, `Char` is one scalar, `Color` is `0xRRGGBB`, and the numeric
//! variants are parsed values. `Length` and `Duration` keep their unit.

use necrosis_diags::Span;

/// A parsed source file.
#[derive(Debug, Clone, PartialEq)]
pub struct Tome {
    pub items: Vec<Spanned<TomeItem>>,
}

/// A node paired with the span it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Spanned<T> {
    pub node: T,
    pub span: Span,
}

/// A top-level declaration.
#[derive(Debug, Clone, PartialEq)]
pub enum TomeItem {
    Rite(RiteDecl),
    /// A parameterless test rite with an implicit void result.
    Culture(RiteDecl),
    /// A C ABI rite. An absent body declares an imported symbol.
    ExternC(RiteDecl),
    Tissue(TissueDecl),
    Enum(EnumDecl),
    DeriveCopy(Type),
    TypeAlias(TypeAlias),
    Graft(GraftDecl),
    Impl(ImplBlock),
    Expose(Box<Spanned<TomeItem>>),
    GraftStmt(GraftStmt),
    Fossil(FossilDecl),
    Vessel(VesselDecl),
    Token(TokenDecl),
    Surface(SurfaceDecl),
}

/* ------------------------------------------------------------ declarations */

/// `rite name[generics](params) -> tissue { body }`
#[derive(Debug, Clone, PartialEq)]
pub struct RiteDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub params: Vec<Param>,
    pub ret: Option<Type>,
    pub body: Option<Block>,
    pub span: Span,
}

/// `tissue Name[generics] { field: tissue, ... }`
#[derive(Debug, Clone, PartialEq)]
pub struct TissueDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

/// `tissue Name[generics] { Unit, Variant(int), }`
#[derive(Debug, Clone, PartialEq)]
pub struct EnumDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub variants: Vec<VariantDecl>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VariantDecl {
    pub name: String,
    pub payload: Vec<Type>,
    pub span: Span,
}

/// `tissue Name[generics] = type;`
#[derive(Debug, Clone, PartialEq)]
pub struct TypeAlias {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldDecl {
    pub name: String,
    pub ty: Type,
    pub span: Span,
}

/// `graft Name[generics] { rite sig; ... }`
#[derive(Debug, Clone, PartialEq)]
pub struct GraftDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub items: Vec<GraftItem>,
    pub associated_types: Vec<String>,
    pub span: Span,
}

/// A method signature inside a graft: no body.
#[derive(Debug, Clone, PartialEq)]
pub struct GraftItem {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: Option<Type>,
    pub span: Span,
}

/// `impl [Graft for] Tissue { rites }`
#[derive(Debug, Clone, PartialEq)]
pub struct ImplBlock {
    pub generics: Vec<GenericParam>,
    pub graft: Option<Type>,
    pub ty: Type,
    pub rites: Vec<RiteDecl>,
    pub associated_types: Vec<TypeAlias>,
    pub span: Span,
}

/// `graft std::io as io;`
#[derive(Debug, Clone, PartialEq)]
pub struct GraftStmt {
    pub path: Vec<String>,
    pub alias: Option<String>,
    pub span: Span,
}

/// `fossil NAME: tissue = expr;`
#[derive(Debug, Clone, PartialEq)]
pub struct FossilDecl {
    pub name: String,
    pub ty: Type,
    pub value: Expr,
    pub span: Span,
}

/// `vessel [mut] name[: tissue] [= expr];`
#[derive(Debug, Clone, PartialEq)]
pub struct VesselDecl {
    pub mutable: bool,
    pub name: String,
    pub ty: Option<Type>,
    pub init: Option<Expr>,
    pub span: Span,
}

/// `vessel [mut] (a, b)[: tissue] = expr;`
///
/// The pattern holds only bindings, wildcards and nested tuples, so it always matches.
#[derive(Debug, Clone, PartialEq)]
pub struct UnpackDecl {
    pub mutable: bool,
    pub pattern: Pattern,
    pub ty: Option<Type>,
    pub init: Expr,
    pub span: Span,
}

/// `token path.to.name: tissue = expr [{ variant = expr; }];`
#[derive(Debug, Clone, PartialEq)]
pub struct TokenDecl {
    pub path: Vec<String>,
    pub ty: Type,
    pub value: Expr,
    pub variants: Vec<TokenVariant>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TokenVariant {
    pub name: String,
    pub value: Expr,
    pub span: Span,
}

/// `surface Name(params) { items }`
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub body: SurfaceBody,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceBody {
    pub items: Vec<Spanned<SurfaceItem>>,
    pub span: Span,
}

/// One statement-level item inside a surface body.
#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceItem {
    Property(Property),
    Element(ElementExpr),
    Derived(DerivedDecl),
    Vessel(VesselDecl),
    Ambient(AmbientStmt),
    When(WhenBlock),
}

/// `padding: token.space.lg;`
#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    pub path: Vec<String>,
    pub value: Expr,
    pub span: Span,
}

/// `Column(spacing: token.space.md) style type.body { children }`
#[derive(Debug, Clone, PartialEq)]
pub struct ElementExpr {
    pub name: String,
    pub args: Vec<Expr>,
    pub style: Option<Vec<String>>,
    pub body: Option<SurfaceBody>,
    pub span: Span,
}

/// `derived name: tissue = expr;`
#[derive(Debug, Clone, PartialEq)]
pub struct DerivedDecl {
    pub name: String,
    pub ty: Type,
    pub value: Expr,
    pub span: Span,
}

/// `ambient name: tissue = expr { ... }`
#[derive(Debug, Clone, PartialEq)]
pub struct AmbientStmt {
    pub name: String,
    pub ty: Type,
    pub value: Expr,
    pub body: SurfaceBody,
    pub span: Span,
}

/// `when condition { ... }`
#[derive(Debug, Clone, PartialEq)]
pub struct WhenBlock {
    pub condition: Expr,
    pub body: SurfaceBody,
    pub span: Span,
}

/* --------------------------------------------------------------- statements */

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub stmts: Vec<Spanned<Stmt>>,
    /// An expression without a trailing semicolon that supplies the block value.
    pub tail: Option<Box<Spanned<Expr>>>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Let(VesselDecl),
    Unpack(UnpackDecl),
    Fossil(FossilDecl),
    Return(Option<Expr>),
    If(IfExpr),
    While(WhileStmt),
    For(ForStmt),
    Match(MatchExpr),
    Break(Option<Expr>),
    Continue,
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct IfExpr {
    pub condition: Box<Expr>,
    pub then_block: Block,
    pub else_branch: Option<Box<Expr>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WhileStmt {
    pub condition: Expr,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForStmt {
    pub binding: String,
    pub iterable: Expr,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchExpr {
    pub scrutinee: Box<Expr>,
    pub arms: Vec<Arm>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arm {
    pub pattern: Pattern,
    pub body: Expr,
    pub span: Span,
}

/* ---------------------------------------------------------------- patterns */

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Ident(String),
    Binding(String),
    Wildcard,
    Literal(Expr),
    Tuple(Vec<Pattern>),
    Variant(Vec<String>, Vec<Pattern>),
    Struct(Vec<String>, Vec<(String, Pattern)>),
}

impl Pattern {
    /// Every name the pattern binds, in source order.
    #[must_use]
    pub fn bindings(&self) -> Vec<&str> {
        match self {
            Self::Ident(name) | Self::Binding(name) => vec![name],
            Self::Wildcard | Self::Literal(_) => Vec::new(),
            Self::Tuple(items) | Self::Variant(_, items) => {
                items.iter().flat_map(Self::bindings).collect()
            }
            Self::Struct(_, fields) => fields
                .iter()
                .flat_map(|(_, pattern)| pattern.bindings())
                .collect(),
        }
    }
}

/* ------------------------------------------------------------- expressions */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Concat,
    Mul,
    Div,
    Rem,
    Eq,
    Neq,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
    Assign,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Neg,
    Ref,
    RefMut,
    Owned,
    Deref,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Str(String),
    Char(char),
    Bool(bool),
    Color(u32),
    Length(f64, String),
    Duration(f64, String),
    Ident(String),
    Path(Vec<String>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Unary(UnaryOp, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    Field(Box<Expr>, String),
    Method(Box<Expr>, String, Vec<Expr>),
    Try(Box<Expr>),
    Array(Vec<Expr>),
    Struct(String, Vec<(String, Expr)>),
    Record(Vec<(String, Expr)>),
    Match(MatchExpr),
    If(IfExpr),
    Block(Block),
    Tuple(Vec<Expr>),
    Range(Box<Expr>, Box<Expr>, bool),
    Closure(Vec<Param>, Block),
    NamedArgument(String, Box<Expr>),
    Return(Box<Expr>),
    Underscore,
}

/* -------------------------------------------------------------------- types */

impl Expr {
    /// Extract the dotted name from a design token reference.
    #[must_use]
    pub fn design_token_name(&self) -> Option<String> {
        let mut base = self;
        let mut parts = Vec::new();
        while let Self::Field(parent, name) = base {
            parts.push(name.as_str());
            base = parent;
        }
        if parts.is_empty() || !matches!(base, Self::Ident(name) if name == "token") {
            return None;
        }
        parts.reverse();
        Some(parts.join("."))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenericParam {
    pub name: String,
    pub bound: Option<Type>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Type,
    pub span: Span,
}

/// A tissue annotation, e.g. `int`, `Vec[T]`, `&mut str`, `fn(int) -> bool`.
#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    /// A possibly-qualified name with optional generic arguments.
    Named { path: Vec<String>, args: Vec<Type> },
    /// `&T` or `&mut T`.
    Ref { mutable: bool, inner: Box<Type> },
    /// `&'name T` or `&'name mut T` in a reference signature.
    RegionRef {
        lifetime: String,
        mutable: bool,
        inner: Box<Type>,
    },
    /// `~T`.
    Owned(Box<Type>),
    /// `[T]`.
    Slice(Box<Type>),
    /// `[T; N]`.
    Array(Box<Type>, Option<Box<Expr>>),
    /// `fn(T, U) -> V`.
    Fn {
        params: Vec<Type>,
        ret: Option<Box<Type>>,
    },
    /// `(T, U)`.
    Tuple(Vec<Type>),
    /// `()`.
    Unit,
}
