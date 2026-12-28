//! Recursive-descent parsing with precedence climbing and syntax recovery.

use necrosis_diags::{FileId, Lesion, Severity, Span};

use crate::ast::{
    AmbientStmt, Arm, BinOp, Block, DerivedDecl, ElementExpr, EnumDecl, Expr, FieldDecl, ForStmt,
    FossilDecl, GenericParam, GraftDecl, GraftItem, GraftStmt, IfExpr, ImplBlock, MatchExpr, Param,
    Pattern, Property, RiteDecl, Spanned, Stmt, SurfaceBody, SurfaceDecl, SurfaceItem, TissueDecl,
    TokenDecl, TokenVariant, Tome, TomeItem, Type, TypeAlias, UnaryOp, UnpackDecl, VariantDecl,
    VesselDecl, WhenBlock, WhileStmt,
};
use crate::lexer::lex;
use crate::token::{Token, TokenKind};

/// The result of parsing a file.
#[derive(Debug, Clone)]
pub struct ParseResult {
    pub tome: Tome,
    pub lesions: Vec<Lesion>,
}

/// Parses a source string into a Tome.
///
/// This is the main entry point; it lexes the source and then parses the
/// token stream.
#[must_use]
pub fn parse_tome(file: FileId, src: &str) -> ParseResult {
    let lex_result = lex(file, src);
    let mut parser = Parser::new(file, lex_result.tokens, lex_result.lesions);
    let tome = parser.parse_tome();
    ParseResult {
        tome,
        lesions: parser.lesions,
    }
}

/// A property position identified by parsing the tokens before the cursor.
pub enum PropertySite {
    Body {
        widget: Option<(String, u32)>,
    },
    Arguments {
        widget: Option<(String, u32)>,
        named: Vec<String>,
        positional: bool,
    },
}

impl PropertySite {
    fn hide_shadowed_widget(&mut self, shadows: impl FnOnce(&str, u32) -> bool) {
        let widget = match self {
            Self::Body { widget } | Self::Arguments { widget, .. } => widget,
        };
        if widget
            .as_ref()
            .is_some_and(|(name, start)| shadows(name, *start))
        {
            *widget = None;
        }
    }
}

/// Parse a token prefix ending in EOF to determine where a name can be entered.
#[must_use]
pub fn property_site(file: FileId, tokens: Vec<Token>) -> Option<PropertySite> {
    let mut parser = Parser::new(file, tokens, Vec::new());
    parser.probe_properties = true;
    parser.parse_tome();
    parser.property_site
}

enum BlockPart {
    Statement(Stmt),
    Tail(Spanned<Expr>),
}

struct Parser {
    file: FileId,
    tokens: Vec<Token>,
    position: usize,
    depth: usize,
    lesions: Vec<Lesion>,
    probe_properties: bool,
    property_site: Option<PropertySite>,
}

impl Parser {
    fn new(file: FileId, mut tokens: Vec<Token>, lesions: Vec<Lesion>) -> Self {
        tokens.retain(|token| token.kind != TokenKind::Doc);
        Self {
            file,
            tokens,
            position: 0,
            depth: 0,
            lesions,
            probe_properties: false,
            property_site: None,
        }
    }

    fn parse_tome(&mut self) -> Tome {
        let mut items = Vec::new();
        while !self.at_end() {
            let before = self.position;
            if let Some(item) = self.parse_tome_item() {
                items.push(item);
            } else {
                if self.position == before {
                    self.bump();
                }
                self.synchronize_tome();
            }
        }
        Tome { items }
    }

    fn parse_tome_item(&mut self) -> Option<Spanned<TomeItem>> {
        self.nested(Self::parse_tome_item_inner)
    }

    fn parse_tome_item_inner(&mut self) -> Option<Spanned<TomeItem>> {
        let start = self.current_span().start;
        let node = match self.peek_kind() {
            Some(TokenKind::Rite) => self.parse_rite_decl().map(TomeItem::Rite),
            Some(TokenKind::Culture) => self.parse_culture().map(TomeItem::Culture),
            Some(TokenKind::Extern) => self.parse_extern_c().map(TomeItem::ExternC),
            Some(TokenKind::Tissue) => self.parse_tissue_decl(),
            Some(TokenKind::Ident) if self.starts_derive() => self.parse_derive_copy(),
            Some(TokenKind::Graft) => self.parse_graft(),

            Some(TokenKind::Impl) => self.parse_impl_block().map(TomeItem::Impl),
            Some(TokenKind::Expose) => self.parse_expose().map(TomeItem::Expose),
            Some(TokenKind::Fossil) => self.parse_fossil_decl().map(TomeItem::Fossil),
            Some(TokenKind::Vessel) => self.parse_vessel_decl().map(TomeItem::Vessel),
            Some(TokenKind::Token) => self.parse_token_decl().map(TomeItem::Token),
            Some(TokenKind::Surface) => self.parse_surface_decl().map(TomeItem::Surface),
            _ => {
                self.error(
                    "E003",
                    "expected a tome item",
                    Some("items start with `rite`, `culture`, `extern`, `tissue`, `graft`, `impl`, `expose`, `fossil`, `vessel`, `token`, or `surface`"),
                    Some("start a new item"),
                );
                return None;
            }
        }?;
        let end = self.prev_span().end;
        Some(Spanned {
            node,
            span: Span {
                file: self.file,
                start,
                end,
            },
        })
    }

    fn starts_derive(&self) -> bool {
        self.peek()
            .is_some_and(|token| token.kind == TokenKind::Ident && token.text == "derive")
    }

    fn parse_derive_copy(&mut self) -> Option<TomeItem> {
        self.bump();
        if !self
            .peek()
            .is_some_and(|token| token.kind == TokenKind::Ident && token.text == "Copy")
        {
            self.error("E003", "expected `Copy` after `derive`", None, None);
            return None;
        }
        self.bump();
        self.expect(TokenKind::For)?;
        let ty = self.parse_type()?;
        self.expect(TokenKind::Semi)?;
        Some(TomeItem::DeriveCopy(ty))
    }

    fn parse_rite_decl(&mut self) -> Option<RiteDecl> {
        self.parse_rite(self.current_span().start, false)
    }

    fn parse_extern_c(&mut self) -> Option<RiteDecl> {
        let start = self.current_span().start;
        self.expect(TokenKind::Extern)?;
        if !self
            .peek()
            .is_some_and(|token| token.kind == TokenKind::Str && token.text == "\"C\"")
        {
            self.error("E003", "expected `\"C\"` after `extern`", None, None);
            return None;
        }
        self.bump();
        self.parse_rite(start, true)
    }

    fn parse_rite(&mut self, node_start: u32, foreign: bool) -> Option<RiteDecl> {
        self.expect(TokenKind::Rite)?;
        let name = self.expect_ident()?;

        let generics = if self.peek_kind() == Some(TokenKind::LBrack) {
            self.parse_generic_params()?
        } else {
            Vec::new()
        };

        self.expect(TokenKind::LParen)?;
        let params = self.parse_param_list()?;
        self.expect(TokenKind::RParen)?;

        let ret = if self.peek_kind() == Some(TokenKind::Arrow) {
            self.bump();
            Some(self.parse_type()?)
        } else {
            None
        };

        let body = if foreign && self.eat(TokenKind::Semi) {
            None
        } else {
            Some(self.parse_block(false)?)
        };

        let span = self.span_from(node_start);
        Some(RiteDecl {
            name,
            generics,
            params,
            ret,
            body,
            span,
        })
    }

    fn parse_culture(&mut self) -> Option<RiteDecl> {
        let start = self.current_span().start;
        self.expect(TokenKind::Culture)?;
        let name = self.expect_ident()?;
        let body = self.parse_block(false)?;
        Some(RiteDecl {
            name,
            generics: Vec::new(),
            params: Vec::new(),
            ret: None,
            body: Some(body),
            span: self.span_from(start),
        })
    }

    fn parse_tissue_decl(&mut self) -> Option<TomeItem> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::Tissue)?;
        let name = self.expect_ident()?;

        let generics = if self.peek_kind() == Some(TokenKind::LBrack) {
            self.parse_generic_params()?
        } else {
            Vec::new()
        };

        if self.eat(TokenKind::Assign) {
            let ty = self.parse_type()?;
            self.expect(TokenKind::Semi)?;
            return Some(TomeItem::TypeAlias(TypeAlias {
                name,
                generics,
                ty,
                span: self.span_from(node_start),
            }));
        }

        self.expect(TokenKind::LBrace)?;
        if self.peek_kind() == Some(TokenKind::Ident)
            && self.tokens.get(self.position + 1).is_some_and(|token| {
                matches!(
                    token.kind,
                    TokenKind::Comma | TokenKind::LParen | TokenKind::RBrace
                )
            })
        {
            let variants = self.parse_variants()?;
            self.expect(TokenKind::RBrace)?;
            return Some(TomeItem::Enum(EnumDecl {
                name,
                generics,
                variants,
                span: self.span_from(node_start),
            }));
        }
        let mut fields = Vec::new();
        while self.peek_kind() != Some(TokenKind::RBrace) && !self.at_end() {
            let field_start = self.current_span().start;
            let field_name = self.expect_ident()?;
            self.expect(TokenKind::Colon)?;
            let field_type = self.parse_type()?;
            self.expect(TokenKind::Comma)?;

            fields.push(FieldDecl {
                name: field_name,
                ty: field_type,
                span: Span {
                    file: self.file,
                    start: field_start,
                    end: self.prev_span().end,
                },
            });
        }
        self.expect(TokenKind::RBrace)?;

        let span = self.span_from(node_start);
        Some(TomeItem::Tissue(TissueDecl {
            name,
            generics,
            fields,
            span,
        }))
    }

    fn parse_variants(&mut self) -> Option<Vec<VariantDecl>> {
        let mut variants = Vec::new();
        while self.peek_kind() != Some(TokenKind::RBrace) && !self.at_end() {
            let start = self.current_span().start;
            let name = self.expect_ident()?;
            let mut payload = Vec::new();
            if self.eat(TokenKind::LParen) {
                while self.peek_kind() != Some(TokenKind::RParen) && !self.at_end() {
                    payload.push(self.parse_type()?);
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(TokenKind::RParen)?;
            }
            variants.push(VariantDecl {
                name,
                payload,
                span: self.span_from(start),
            });
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        Some(variants)
    }

    fn parse_graft(&mut self) -> Option<TomeItem> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::Graft)?;
        let name = self.expect_ident()?;
        if !matches!(
            self.peek_kind(),
            Some(TokenKind::LBrace | TokenKind::LBrack)
        ) {
            let mut path = vec![name];
            while self.eat(TokenKind::PathSep) {
                path.push(self.expect_ident()?);
            }
            let alias = if self.eat(TokenKind::As) {
                Some(self.expect_ident()?)
            } else {
                None
            };
            self.expect(TokenKind::Semi)?;
            return Some(TomeItem::GraftStmt(GraftStmt {
                path,
                alias,
                span: self.span_from(node_start),
            }));
        }

        let generics = if self.peek_kind() == Some(TokenKind::LBrack) {
            self.parse_generic_params()?
        } else {
            Vec::new()
        };

        self.expect(TokenKind::LBrace)?;
        let mut items = Vec::new();
        let mut associated_types = Vec::new();
        while self.peek_kind() != Some(TokenKind::RBrace) && !self.at_end() {
            if self.eat(TokenKind::Tissue) {
                associated_types.push(self.expect_ident()?);
                self.expect(TokenKind::Semi)?;
            } else {
                items.push(self.parse_graft_item()?);
            }
        }
        self.expect(TokenKind::RBrace)?;

        let span = self.span_from(node_start);
        Some(TomeItem::Graft(GraftDecl {
            name,
            generics,
            items,
            associated_types,
            span,
        }))
    }

    fn parse_graft_item(&mut self) -> Option<GraftItem> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::Rite)?;
        let name = self.expect_ident()?;
        self.expect(TokenKind::LParen)?;
        let params = self.parse_param_list()?;
        self.expect(TokenKind::RParen)?;

        let ret = if self.peek_kind() == Some(TokenKind::Arrow) {
            self.bump();
            Some(self.parse_type()?)
        } else {
            None
        };

        self.expect(TokenKind::Semi)?;

        let span = self.span_from(node_start);
        Some(GraftItem {
            name,
            params,
            ret,
            span,
        })
    }

    fn parse_param_list(&mut self) -> Option<Vec<Param>> {
        let mut params = Vec::new();
        if self.peek_kind() != Some(TokenKind::RParen) {
            loop {
                let start = self.current_span().start;
                let borrowed = if params.is_empty()
                    && matches!(self.peek_kind(), Some(TokenKind::Amp | TokenKind::AmpMut))
                {
                    Some(
                        self.eat(TokenKind::AmpMut) || {
                            self.bump();
                            self.eat(TokenKind::Mut)
                        },
                    )
                } else {
                    None
                };
                let name = self.expect_ident()?;
                let ty = if name == "self"
                    && params.is_empty()
                    && self.peek_kind() != Some(TokenKind::Colon)
                {
                    let self_type = Type::Named {
                        path: vec!["Self".into()],
                        args: Vec::new(),
                    };
                    borrowed.map_or(self_type.clone(), |mutable| Type::Ref {
                        mutable,
                        inner: Box::new(self_type),
                    })
                } else {
                    if borrowed.is_some() {
                        self.error(
                            "E003",
                            "only a self receiver may start with a reference",
                            None,
                            None,
                        );
                        return None;
                    }
                    self.expect(TokenKind::Colon)?;
                    self.parse_type()?
                };
                params.push(Param {
                    name,
                    ty,
                    span: Span {
                        file: self.file,
                        start,
                        end: self.prev_span().end,
                    },
                });

                if self.peek_kind() != Some(TokenKind::Comma) {
                    break;
                }
                self.bump();
            }
        }
        Some(params)
    }

    fn parse_generic_params(&mut self) -> Option<Vec<GenericParam>> {
        self.expect(TokenKind::LBrack)?;
        let mut params = Vec::new();
        if self.peek_kind() != Some(TokenKind::RBrack) {
            loop {
                let name = self.expect_ident()?;
                let bound = if self.peek_kind() == Some(TokenKind::Colon) {
                    self.bump();
                    Some(self.parse_type()?)
                } else {
                    None
                };
                params.push(GenericParam { name, bound });

                if self.peek_kind() != Some(TokenKind::Comma) {
                    break;
                }
                self.bump();
            }
        }
        self.expect(TokenKind::RBrack)?;
        Some(params)
    }

    fn parse_type(&mut self) -> Option<Type> {
        self.nested(Self::parse_type_inner)
    }

    fn parse_reference_type(&mut self) -> Option<Type> {
        let prefix = self.bump()?;
        let already_mutable = prefix.kind == TokenKind::AmpMut;
        let lifetime = if self.peek_kind() == Some(TokenKind::Lifetime) {
            Some(self.bump()?.text[1..].to_owned())
        } else {
            None
        };
        let mutable = already_mutable || self.eat(TokenKind::Mut);
        let inner = Box::new(self.parse_type()?);
        Some(match lifetime {
            Some(lifetime) => Type::RegionRef {
                lifetime,
                mutable,
                inner,
            },
            None => Type::Ref { mutable, inner },
        })
    }

    fn parse_type_inner(&mut self) -> Option<Type> {
        match self.peek_kind() {
            Some(TokenKind::Amp | TokenKind::AmpMut) => self.parse_reference_type(),
            Some(TokenKind::Tilde) => {
                self.bump();
                let inner = Box::new(self.parse_type()?);
                Some(Type::Owned(inner))
            }
            Some(TokenKind::LBrack) => {
                self.bump();
                let element = self.parse_type()?;
                if self.peek_kind() == Some(TokenKind::Semi) {
                    self.bump();
                    let size = self.parse_expr()?;
                    self.expect(TokenKind::RBrack)?;
                    Some(Type::Array(Box::new(element), Some(Box::new(size))))
                } else {
                    self.expect(TokenKind::RBrack)?;
                    Some(Type::Slice(Box::new(element)))
                }
            }
            Some(TokenKind::LParen) => {
                self.bump();
                if self.peek_kind() == Some(TokenKind::RParen) {
                    self.bump();
                    Some(Type::Unit)
                } else {
                    let first = self.parse_type()?;
                    if self.peek_kind() == Some(TokenKind::Comma) {
                        let mut types = vec![first];
                        while self.peek_kind() == Some(TokenKind::Comma) {
                            self.bump();
                            if self.peek_kind() == Some(TokenKind::RParen) {
                                break;
                            }
                            types.push(self.parse_type()?);
                        }
                        self.expect(TokenKind::RParen)?;
                        Some(Type::Tuple(types))
                    } else {
                        self.expect(TokenKind::RParen)?;
                        Some(Type::Tuple(vec![first]))
                    }
                }
            }
            Some(TokenKind::Ident) if self.peek().is_some_and(|t| t.text == "fn") => {
                self.bump();
                self.expect(TokenKind::LParen)?;
                let mut params = Vec::new();
                while !self.at_end() && self.peek_kind() != Some(TokenKind::RParen) {
                    params.push(self.parse_type()?);
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(TokenKind::RParen)?;
                let ret = if self.eat(TokenKind::Arrow) {
                    Some(Box::new(self.parse_type()?))
                } else {
                    None
                };
                Some(Type::Fn { params, ret })
            }
            _ => {
                let mut path = Vec::new();
                path.push(self.expect_ident()?);
                while self.peek_kind() == Some(TokenKind::PathSep) {
                    self.bump();
                    path.push(self.expect_ident()?);
                }

                let args = if self.peek_kind() == Some(TokenKind::LBrack) {
                    self.bump();
                    let mut type_args = Vec::new();
                    if self.peek_kind() != Some(TokenKind::RBrack) {
                        loop {
                            type_args.push(self.parse_type()?);
                            if self.peek_kind() != Some(TokenKind::Comma) {
                                break;
                            }
                            self.bump();
                        }
                    }
                    self.expect(TokenKind::RBrack)?;
                    type_args
                } else {
                    Vec::new()
                };

                Some(Type::Named { path, args })
            }
        }
    }

    /* ---------------------------------------------------- cursor utilities */

    fn at_end(&self) -> bool {
        self.position >= self.tokens.len() || matches!(self.peek_kind(), Some(TokenKind::Eof))
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn peek_kind(&self) -> Option<TokenKind> {
        self.peek().map(|t| t.kind)
    }

    fn peek_nth_kind(&self, distance: usize) -> Option<TokenKind> {
        self.tokens.get(self.position + distance).map(|t| t.kind)
    }

    fn bump(&mut self) -> Option<&Token> {
        let position = self.position;
        self.position += usize::from(position < self.tokens.len());
        self.tokens.get(position)
    }

    fn current_span(&self) -> Span {
        self.peek().map_or(
            Span {
                file: self.file,
                start: 0,
                end: 0,
            },
            |token| token.span,
        )
    }

    fn prev_span(&self) -> Span {
        if self.position > 0 {
            self.tokens[self.position - 1].span
        } else {
            Span {
                file: self.file,
                start: 0,
                end: 0,
            }
        }
    }

    // Bound recursive descent before native stack space becomes a concern.
    fn nested<T>(&mut self, parse: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        if self.depth >= 96 {
            self.error(
                "E003",
                "syntax nesting limit exceeded",
                None,
                Some("split this construct into smaller parts"),
            );
            return None;
        }
        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;
        result
    }

    fn extend_chain(&mut self, chain: &mut usize) -> Option<()> {
        if *chain >= 128 {
            self.error(
                "E003",
                "expression chain limit exceeded",
                None,
                Some("split the expression into smaller parts"),
            );
            return None;
        }
        *chain += 1;
        Some(())
    }

    fn eat(&mut self, kind: TokenKind) -> bool {
        if self.peek_kind() != Some(kind) {
            return false;
        }
        self.bump();
        true
    }

    fn span_from(&self, start: u32) -> Span {
        Span {
            file: self.file,
            start,
            end: self.prev_span().end,
        }
    }

    fn expect(&mut self, kind: TokenKind) -> Option<()> {
        if self.peek_kind() == Some(kind) {
            self.bump();
            Some(())
        } else {
            let expected = kind.spelling().unwrap_or("<unknown>");
            let found = self.peek().map_or("end of input", |token| {
                token.kind.spelling().unwrap_or_else(|| {
                    if token.kind == TokenKind::Eof {
                        "end of input"
                    } else {
                        token.text.as_str()
                    }
                })
            });
            self.error(
                "E003",
                &format!("expected `{expected}`, found `{found}`"),
                Some(&format!("the parser was looking for `{expected}` here")),
                Some(&format!("write `{expected}`")),
            );
            None
        }
    }

    fn expect_ident(&mut self) -> Option<String> {
        if let Some(TokenKind::Ident) = self.peek_kind() {
            let token = self.bump()?;
            Some(token.text.clone())
        } else {
            self.error(
                "E003",
                "expected an identifier",
                Some("identifiers start with a letter or underscore"),
                Some("write a name like `x` or `my_rite`"),
            );
            None
        }
    }

    /* ------------------------------------------------- error handling */

    fn error(&mut self, code: &str, message: &str, cause: Option<&str>, prognosis: Option<&str>) {
        let span = self.current_span();
        self.lesions.push(Lesion {
            severity: Severity::Error,
            code: code.to_owned(),
            span,
            message: message.to_owned(),
            cause: cause.map(ToOwned::to_owned),
            reckoning: Vec::new(),
            prognosis: prognosis.map(ToOwned::to_owned),
        });
    }

    fn synchronize_tome(&mut self) {
        // Skip tokens until we find something that looks like a tome item start
        while !self.at_end() {
            if self.starts_derive() {
                return;
            }
            match self.peek_kind() {
                Some(
                    TokenKind::Rite
                    | TokenKind::Culture
                    | TokenKind::Extern
                    | TokenKind::Tissue
                    | TokenKind::Graft
                    | TokenKind::Impl
                    | TokenKind::Expose
                    | TokenKind::Fossil
                    | TokenKind::Vessel
                    | TokenKind::Token
                    | TokenKind::Surface,
                ) => return,
                _ => {
                    self.bump();
                }
            }
        }
    }

    fn starts_tome_only_item(&self) -> bool {
        match self.peek_kind() {
            Some(TokenKind::Rite) => self
                .tokens
                .get(self.position + 1)
                .is_some_and(|next| next.kind == TokenKind::Ident),
            Some(
                TokenKind::Tissue
                | TokenKind::Culture
                | TokenKind::Extern
                | TokenKind::Graft
                | TokenKind::Impl
                | TokenKind::Expose
                | TokenKind::Surface,
            ) => true,
            _ => false,
        }
    }

    fn synchronize_statement(&mut self) {
        while !self.at_end() && !self.starts_tome_only_item() {
            match self.peek_kind() {
                Some(TokenKind::Semi) => {
                    self.bump();
                    return;
                }
                Some(
                    TokenKind::RBrace
                    | TokenKind::Vessel
                    | TokenKind::Fossil
                    | TokenKind::Return
                    | TokenKind::If
                    | TokenKind::While
                    | TokenKind::For
                    | TokenKind::Match
                    | TokenKind::Break
                    | TokenKind::Continue,
                ) => return,
                _ => {
                    self.bump();
                }
            }
        }
    }

    fn parse_impl_block(&mut self) -> Option<ImplBlock> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::Impl)?;

        let generics = if self.peek_kind() == Some(TokenKind::LBrack) {
            self.parse_generic_params()?
        } else {
            Vec::new()
        };

        let first = self.parse_type()?;
        let (graft, ty) = if self.eat(TokenKind::For) {
            (Some(first), self.parse_type()?)
        } else {
            (None, first)
        };

        self.expect(TokenKind::LBrace)?;
        let mut rites = Vec::new();
        let mut associated_types = Vec::new();
        while self.peek_kind() != Some(TokenKind::RBrace) && !self.at_end() {
            if self.peek_kind() == Some(TokenKind::Rite) {
                rites.push(self.parse_rite_decl()?);
            } else if graft.is_some() && self.peek_kind() == Some(TokenKind::Tissue) {
                let start = self.current_span().start;
                self.bump();
                let name = self.expect_ident()?;
                self.expect(TokenKind::Assign)?;
                let ty = self.parse_type()?;
                self.expect(TokenKind::Semi)?;
                associated_types.push(TypeAlias {
                    name,
                    generics: Vec::new(),
                    ty,
                    span: self.span_from(start),
                });
            } else {
                self.expect(TokenKind::Rite)?;
            }
        }
        self.expect(TokenKind::RBrace)?;

        let span = self.span_from(node_start);
        Some(ImplBlock {
            generics,
            graft,
            ty,
            rites,
            associated_types,
            span,
        })
    }

    fn parse_expose(&mut self) -> Option<Box<Spanned<TomeItem>>> {
        self.expect(TokenKind::Expose)?;
        let item = self.parse_tome_item()?;
        Some(Box::new(item))
    }

    fn parse_fossil_decl(&mut self) -> Option<FossilDecl> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::Fossil)?;
        let name = self.expect_ident()?;
        self.expect(TokenKind::Colon)?;
        let ty = self.parse_type()?;
        self.expect(TokenKind::Assign)?;
        let value = self.parse_expr()?;
        self.expect(TokenKind::Semi)?;

        let span = self.span_from(node_start);
        Some(FossilDecl {
            name,
            ty,
            value,
            span,
        })
    }

    fn parse_vessel_decl(&mut self) -> Option<VesselDecl> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::Vessel)?;
        let mutable = self.peek_kind() == Some(TokenKind::Mut);
        if mutable {
            self.bump();
        }
        let name = self.expect_ident()?;
        let ty = if self.peek_kind() == Some(TokenKind::Colon) {
            self.bump();
            Some(self.parse_type()?)
        } else {
            None
        };
        let init = if self.peek_kind() == Some(TokenKind::Assign) {
            self.bump();
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect(TokenKind::Semi)?;

        let span = self.span_from(node_start);
        Some(VesselDecl {
            mutable,
            name,
            ty,
            init,
            span,
        })
    }

    fn parse_vessel_stmt(&mut self) -> Option<Stmt> {
        let mutable = self.peek_nth_kind(1) == Some(TokenKind::Mut);
        if self.peek_nth_kind(1 + usize::from(mutable)) != Some(TokenKind::LParen) {
            return self.parse_vessel_decl().map(Stmt::Let);
        }
        let node_start = self.current_span().start;
        self.bump();
        if mutable {
            self.bump();
        }
        let pattern = self.nested(Self::parse_vessel_tuple)?;
        let ty = if self.eat(TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(TokenKind::Assign)?;
        let init = self.parse_expr()?;
        self.expect(TokenKind::Semi)?;
        Some(Stmt::Unpack(UnpackDecl {
            mutable,
            pattern,
            ty,
            init,
            span: self.span_from(node_start),
        }))
    }

    /// A tuple of names, `_` and nested tuples: the only shapes that cannot fail to match.
    fn parse_vessel_tuple(&mut self) -> Option<Pattern> {
        self.expect(TokenKind::LParen)?;
        let mut items = Vec::new();
        while self.peek_kind() != Some(TokenKind::RParen) && !self.at_end() {
            items.push(if self.peek_kind() == Some(TokenKind::LParen) {
                self.nested(Self::parse_vessel_tuple)?
            } else {
                match self.expect_ident()?.as_str() {
                    "_" => Pattern::Wildcard,
                    name => Pattern::Binding(name.into()),
                }
            });
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RParen)?;
        if items.len() < 2 {
            self.error(
                "E003",
                "a vessel tuple needs at least two parts",
                None,
                Some("write `vessel name = value;` for a single value"),
            );
            return None;
        }
        Some(Pattern::Tuple(items))
    }

    fn parse_token_decl(&mut self) -> Option<TokenDecl> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::Token)?;

        let mut path = Vec::new();
        path.push(self.expect_ident()?);
        while self.peek_kind() == Some(TokenKind::Dot) {
            self.bump();
            path.push(self.expect_ident()?);
        }

        self.expect(TokenKind::Colon)?;
        let ty = self.parse_type()?;
        self.expect(TokenKind::Assign)?;
        let value = if self.eat(TokenKind::LBrace) {
            Expr::Record(self.parse_record_fields()?)
        } else {
            self.parse_head()?
        };

        let mut variants = Vec::new();
        if self.peek_kind() == Some(TokenKind::LBrace) {
            self.bump();
            while self.peek_kind() != Some(TokenKind::RBrace) && !self.at_end() {
                let variant_start = self.current_span().start;
                let name = self.expect_ident()?;
                self.expect(TokenKind::Assign)?;
                let value = if self.eat(TokenKind::LBrace) {
                    Expr::Record(self.parse_record_fields()?)
                } else {
                    self.parse_expr()?
                };
                self.expect(TokenKind::Semi)?;
                variants.push(TokenVariant {
                    name,
                    value,
                    span: self.span_from(variant_start),
                });
            }
            self.expect(TokenKind::RBrace)?;
        }

        if variants.is_empty() {
            self.expect(TokenKind::Semi)?;
        } else {
            self.eat(TokenKind::Semi);
        }

        let span = self.span_from(node_start);
        Some(TokenDecl {
            path,
            ty,
            value,
            variants,
            span,
        })
    }

    fn parse_surface_decl(&mut self) -> Option<SurfaceDecl> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::Surface)?;
        let name = self.expect_ident()?;
        let params = if self.eat(TokenKind::LParen) {
            let params = self.parse_param_list()?;
            self.expect(TokenKind::RParen)?;
            params
        } else {
            Vec::new()
        };
        let body = self.parse_surface_body(None);
        if let Some(site) = &mut self.property_site {
            site.hide_shadowed_widget(|name, _| params.iter().any(|param| param.name == name));
        }
        let body = body?;

        let span = self.span_from(node_start);
        Some(SurfaceDecl {
            name,
            params,
            body,
            span,
        })
    }

    fn parse_surface_body(&mut self, widget: Option<(&str, u32)>) -> Option<SurfaceBody> {
        self.nested(|parser| parser.parse_surface_body_inner(widget))
    }

    fn parse_surface_body_inner(&mut self, widget: Option<(&str, u32)>) -> Option<SurfaceBody> {
        let start = self.current_span().start;
        self.expect(TokenKind::LBrace)?;
        let mut items: Vec<Spanned<SurfaceItem>> = Vec::new();
        while self.peek_kind() != Some(TokenKind::RBrace) && !self.at_end() {
            let Some(item) = self.parse_surface_item(widget) else {
                if let Some(site) = &mut self.property_site {
                    site.hide_shadowed_widget(|name, start| {
                        items
                            .iter()
                            .take_while(|item| item.span.start < start)
                            .any(|item| match &item.node {
                                SurfaceItem::Derived(declaration) => declaration.name == name,
                                SurfaceItem::Vessel(declaration) => declaration.name == name,
                                _ => false,
                            })
                    });
                }
                return None;
            };
            items.push(item);
        }
        if self.probe_properties && self.at_end() {
            self.property_site = Some(PropertySite::Body {
                widget: widget.map(|(name, start)| (name.to_owned(), start)),
            });
            return None;
        }
        self.expect(TokenKind::RBrace)?;

        Some(SurfaceBody {
            items,
            span: Span {
                file: self.file,
                start,
                end: self.prev_span().end,
            },
        })
    }

    fn parse_surface_item(&mut self, widget: Option<(&str, u32)>) -> Option<Spanned<SurfaceItem>> {
        let start = self.current_span().start;
        let node = match self.peek_kind() {
            Some(TokenKind::Derived) => self.parse_derived_decl().map(SurfaceItem::Derived),
            Some(TokenKind::Vessel) => self.parse_vessel_decl().map(SurfaceItem::Vessel),
            Some(TokenKind::Ambient) => self.parse_ambient_stmt(widget).map(SurfaceItem::Ambient),
            Some(TokenKind::When) => self.parse_when_block(widget).map(SurfaceItem::When),
            Some(TokenKind::Ident) => {
                let name = self.expect_ident()?;
                if matches!(self.peek_kind(), Some(TokenKind::Dot | TokenKind::Colon)) {
                    let mut path = vec![name];
                    while self.eat(TokenKind::Dot) {
                        path.push(self.expect_ident()?);
                    }
                    self.expect(TokenKind::Colon)?;
                    let value = self.parse_expr()?;
                    if !self.eat(TokenKind::Comma) && self.peek_kind() != Some(TokenKind::RBrace) {
                        self.expect(TokenKind::Semi)?;
                    }
                    Some(SurfaceItem::Property(Property {
                        path,
                        value,
                        span: self.span_from(start),
                    }))
                } else {
                    self.parse_element_expr(start, name)
                        .map(SurfaceItem::Element)
                }
            }
            _ => {
                self.error(
                    "E003",
                    "expected surface item",
                    Some("surface items are `derived`, `vessel`, `ambient`, `when`, properties, or elements"),
                    Some("start a new item"),
                );
                None
            }
        }?;
        let end = self.prev_span().end;
        Some(Spanned {
            node,
            span: Span {
                file: self.file,
                start,
                end,
            },
        })
    }

    fn parse_block(&mut self, allow_tail: bool) -> Option<Block> {
        self.nested(|parser| parser.parse_block_inner(allow_tail))
    }

    fn parse_block_inner(&mut self, allow_tail: bool) -> Option<Block> {
        let start = self.current_span().start;
        self.expect(TokenKind::LBrace)?;
        let mut stmts = Vec::new();
        let mut tail = None;
        while self.peek_kind() != Some(TokenKind::RBrace) && !self.at_end() {
            if self.starts_tome_only_item() {
                break;
            }
            let before = self.position;
            let part_start = self.current_span().start;
            match self.parse_block_part(allow_tail) {
                Some(BlockPart::Statement(node)) => stmts.push(Spanned {
                    node,
                    span: self.span_from(part_start),
                }),
                Some(BlockPart::Tail(expr)) => {
                    tail = Some(Box::new(expr));
                    break;
                }
                None => {
                    if self.position == before && self.peek_kind() != Some(TokenKind::RBrace) {
                        self.bump();
                    }
                    self.synchronize_statement();
                }
            }
        }
        self.expect(TokenKind::RBrace)?;

        Some(Block {
            stmts,
            tail,
            span: Span {
                file: self.file,
                start,
                end: self.prev_span().end,
            },
        })
    }

    fn parse_expr(&mut self) -> Option<Expr> {
        self.parse_binary_expr(0, true)
    }

    fn parse_head(&mut self) -> Option<Expr> {
        self.parse_binary_expr(0, false)
    }

    fn parse_binary_expr(&mut self, min_precedence: u8, allow_struct: bool) -> Option<Expr> {
        self.nested(|parser| parser.parse_binary_expr_inner(min_precedence, allow_struct))
    }

    fn parse_binary_expr_inner(&mut self, min_precedence: u8, allow_struct: bool) -> Option<Expr> {
        let mut left = self.parse_prefix_expr(allow_struct)?;
        let mut chain = 0;
        loop {
            let op = self.parse_binary_op();
            let range = self.peek_kind();
            let precedence = match (op, range) {
                (Some(op), _) => match op {
                    BinOp::Assign => 1,
                    BinOp::Or => 3,
                    BinOp::And => 4,
                    BinOp::Eq | BinOp::Neq => 5,
                    BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => 6,
                    BinOp::BitOr => 7,
                    BinOp::BitXor => 8,
                    BinOp::BitAnd => 9,
                    BinOp::Shl | BinOp::Shr => 10,
                    BinOp::Add | BinOp::Sub | BinOp::Concat => 11,
                    BinOp::Mul | BinOp::Div | BinOp::Rem => 12,
                },
                (None, Some(TokenKind::DotDot | TokenKind::DotDotEq)) => 2,
                _ => break,
            };
            if precedence < min_precedence {
                break;
            }
            self.extend_chain(&mut chain)?;
            self.bump();
            let right = self.parse_binary_expr(
                precedence + u8::from(op != Some(BinOp::Assign)),
                allow_struct,
            )?;
            left = match op {
                Some(op) => Expr::Binary(op, Box::new(left), Box::new(right)),
                None => Expr::Range(
                    Box::new(left),
                    Box::new(right),
                    range == Some(TokenKind::DotDotEq),
                ),
            };
        }
        Some(left)
    }

    fn parse_binary_op(&self) -> Option<BinOp> {
        match self.peek_kind() {
            Some(TokenKind::Plus) => Some(BinOp::Add),
            Some(TokenKind::Minus) => Some(BinOp::Sub),
            Some(TokenKind::Star) => Some(BinOp::Mul),
            Some(TokenKind::Slash) => Some(BinOp::Div),
            Some(TokenKind::Percent) => Some(BinOp::Rem),
            Some(TokenKind::Eq) => Some(BinOp::Eq),
            Some(TokenKind::Neq) => Some(BinOp::Neq),
            Some(TokenKind::Lt) => Some(BinOp::Lt),
            Some(TokenKind::Gt) => Some(BinOp::Gt),
            Some(TokenKind::Le) => Some(BinOp::Le),
            Some(TokenKind::Ge) => Some(BinOp::Ge),
            Some(TokenKind::AndAnd) => Some(BinOp::And),
            Some(TokenKind::OrOr) => Some(BinOp::Or),
            Some(TokenKind::Assign) => Some(BinOp::Assign),
            Some(TokenKind::PlusPlus) => Some(BinOp::Concat),
            // Between two operands `&` is the operator; `parse_prefix_expr`
            // takes it as a reference at the start of one.
            Some(TokenKind::Amp) => Some(BinOp::BitAnd),
            Some(TokenKind::Pipe) => Some(BinOp::BitOr),
            Some(TokenKind::Caret) => Some(BinOp::BitXor),
            Some(TokenKind::Shl) => Some(BinOp::Shl),
            Some(TokenKind::Shr) => Some(BinOp::Shr),
            _ => None,
        }
    }

    fn parse_prefix_expr(&mut self, allow_struct: bool) -> Option<Expr> {
        self.nested(|parser| parser.parse_prefix_expr_inner(allow_struct))
    }

    fn parse_prefix_expr_inner(&mut self, allow_struct: bool) -> Option<Expr> {
        match self.peek_kind() {
            Some(TokenKind::Bang) => {
                self.bump();
                let expr = self.parse_prefix_expr(allow_struct)?;
                Some(Expr::Unary(UnaryOp::Not, Box::new(expr)))
            }
            Some(TokenKind::Minus) => {
                self.bump();
                if self.take_min_int() {
                    return Some(Expr::Int(i64::MIN));
                }
                let expr = self.parse_prefix_expr(allow_struct)?;
                Some(Expr::Unary(UnaryOp::Neg, Box::new(expr)))
            }
            Some(TokenKind::Amp | TokenKind::AmpMut) => {
                let mutable = self.eat(TokenKind::AmpMut) || {
                    self.bump();
                    self.eat(TokenKind::Mut)
                };
                let expr = self.parse_prefix_expr(allow_struct)?;
                Some(Expr::Unary(
                    if mutable {
                        UnaryOp::RefMut
                    } else {
                        UnaryOp::Ref
                    },
                    Box::new(expr),
                ))
            }
            Some(TokenKind::Star) => {
                self.bump();
                Some(Expr::Unary(
                    UnaryOp::Deref,
                    Box::new(self.parse_prefix_expr(allow_struct)?),
                ))
            }
            Some(TokenKind::Tilde) => {
                self.bump();
                let expr = self.parse_prefix_expr(allow_struct)?;
                Some(Expr::Unary(UnaryOp::Owned, Box::new(expr)))
            }
            _ => self.parse_postfix_expr(allow_struct),
        }
    }

    fn parse_postfix_expr(&mut self, allow_struct: bool) -> Option<Expr> {
        let mut expr = self.parse_primary_expr(allow_struct)?;
        let mut chain = 0;

        while matches!(
            self.peek_kind(),
            Some(TokenKind::Dot | TokenKind::LBrack | TokenKind::LParen | TokenKind::Question)
        ) {
            self.extend_chain(&mut chain)?;
            match self.peek_kind() {
                Some(TokenKind::Dot) => {
                    self.bump();
                    let field = self.expect_ident()?;
                    expr = if self.eat(TokenKind::LParen) {
                        Expr::Method(
                            Box::new(expr),
                            field,
                            self.parse_expr_list(TokenKind::RParen)?,
                        )
                    } else {
                        Expr::Field(Box::new(expr), field)
                    };
                }
                Some(TokenKind::LBrack) => {
                    self.bump();
                    let index = self.parse_expr()?;
                    self.expect(TokenKind::RBrack)?;
                    expr = Expr::Index(Box::new(expr), Box::new(index));
                }
                Some(TokenKind::LParen) => {
                    self.bump();
                    let args = self.parse_expr_list(TokenKind::RParen)?;
                    expr = Expr::Call(Box::new(expr), args);
                }
                Some(TokenKind::Question) => {
                    self.bump();
                    expr = Expr::Try(Box::new(expr));
                }
                _ => break,
            }
        }

        Some(expr)
    }

    // After a minus sign, this one integer magnitude cannot first be stored as i64.
    fn take_min_int(&mut self) -> bool {
        let is_min = self.peek().is_some_and(|token| {
            token.kind == TokenKind::Int
                && token.text.len() >= 19
                && token
                    .text
                    .bytes()
                    .filter(|&b| b != b'_')
                    .skip_while(|&b| b == b'0')
                    .eq(b"9223372036854775808".iter().copied())
        });
        if is_min {
            self.bump();
        }
        is_min
    }

    fn parse_number<T: std::str::FromStr>(&mut self, unit: Option<&str>) -> Option<T> {
        let raw = &self.peek()?.text;
        let digits = unit.map_or(raw.as_str(), |suffix| raw.trim_end_matches(suffix));
        let value = digits.replace('_', "").parse().ok();
        if value.is_none() {
            self.error("E003", "numeric literal is out of range", None, None);
        }
        self.bump();
        value
    }

    fn parse_quoted(&mut self, character: bool) -> Option<Expr> {
        let raw = &self.peek()?.text;
        let mut chars = raw[1..raw.len() - 1].chars();
        let mut decoded = String::new();
        while let Some(ch) = chars.next() {
            let value = if ch == '\\' {
                match chars.next() {
                    Some('n') => '\n',
                    Some('r') => '\r',
                    Some('t') => '\t',
                    Some('0') => '\0',
                    Some(escaped @ ('"' | '\'' | '\\' | '{' | '}')) => escaped,
                    _ => {
                        self.error("E003", "unknown literal escape", None, None);
                        self.bump();
                        return None;
                    }
                }
            } else {
                ch
            };
            decoded.push(value);
        }
        let result = if character {
            let mut values = decoded.chars();
            if let (Some(ch), None) = (values.next(), values.next()) {
                Some(Expr::Char(ch))
            } else {
                self.error(
                    "E003",
                    "character literal must contain one character",
                    None,
                    None,
                );
                None
            }
        } else {
            Some(Expr::Str(decoded))
        };
        self.bump();
        result
    }

    fn parse_primary_expr(&mut self, allow_struct: bool) -> Option<Expr> {
        match self.peek_kind() {
            Some(TokenKind::Int) => self.parse_number(None).map(Expr::Int),
            Some(TokenKind::Float) => self.parse_number(None).map(Expr::Float),
            Some(TokenKind::Str) => self.parse_quoted(false),
            Some(TokenKind::Char) => self.parse_quoted(true),
            Some(TokenKind::True) => {
                self.bump();
                Some(Expr::Bool(true))
            }
            Some(TokenKind::False) => {
                self.bump();
                Some(Expr::Bool(false))
            }
            Some(TokenKind::Color) => self.bump()?.color_value().map(Expr::Color),
            Some(TokenKind::Length) => self
                .parse_number(Some("px"))
                .map(|value| Expr::Length(value, "px".into())),
            Some(TokenKind::Duration) => self
                .parse_number(Some("ms"))
                .map(|value| Expr::Duration(value, "ms".into())),
            Some(TokenKind::Rite) => {
                self.bump();
                self.expect(TokenKind::LParen)?;
                let params = self.parse_param_list()?;
                self.expect(TokenKind::RParen)?;
                Some(Expr::Closure(params, self.parse_block(true)?))
            }
            Some(TokenKind::Token | TokenKind::Ident | TokenKind::Ambient) => {
                self.parse_named_expr(allow_struct)
            }
            Some(TokenKind::LParen) => {
                self.bump();
                if self.peek_kind() == Some(TokenKind::RParen) {
                    self.bump();
                    Some(Expr::Tuple(Vec::new()))
                } else {
                    let first = self.parse_expr()?;
                    if self.peek_kind() == Some(TokenKind::Comma) {
                        let mut elements = vec![first];
                        while self.peek_kind() == Some(TokenKind::Comma) {
                            self.bump();
                            if self.peek_kind() == Some(TokenKind::RParen) {
                                break;
                            }
                            elements.push(self.parse_expr()?);
                        }
                        self.expect(TokenKind::RParen)?;
                        Some(Expr::Tuple(elements))
                    } else {
                        self.expect(TokenKind::RParen)?;
                        Some(first)
                    }
                }
            }
            Some(TokenKind::LBrack) => {
                self.bump();
                let elements = self.parse_expr_list(TokenKind::RBrack)?;
                Some(Expr::Array(elements))
            }
            Some(TokenKind::LBrace) => Some(Expr::Block(self.parse_block(true)?)),
            Some(TokenKind::If) => self.parse_if_expr().map(Expr::If),
            Some(TokenKind::Match) => self.parse_match_expr().map(Expr::Match),
            _ => {
                self.error(
                    "E003",
                    "expected an expression",
                    Some("expressions start with literals, identifiers, or operators"),
                    Some("write a value like `42`, `x`, or `f()`"),
                );
                None
            }
        }
    }

    fn parse_named_expr(&mut self, allow_struct: bool) -> Option<Expr> {
        let name = if self.eat(TokenKind::Token) {
            "token".into()
        } else if self.eat(TokenKind::Ambient) {
            "ambient".into()
        } else {
            self.expect_ident()?
        };
        if allow_struct && self.eat(TokenKind::LBrace) {
            return Some(Expr::Struct(name, self.parse_record_fields()?));
        }
        if name == "_" {
            Some(Expr::Underscore)
        } else {
            let mut path = vec![name];
            while self.peek_kind() == Some(TokenKind::PathSep) {
                self.bump();
                path.push(self.expect_ident()?);
            }
            if path.len() > 1 {
                Some(Expr::Path(path))
            } else {
                Some(Expr::Ident(path[0].clone()))
            }
        }
    }

    fn parse_record_fields(&mut self) -> Option<Vec<(String, Expr)>> {
        let mut fields = Vec::new();
        while !self.at_end() && self.peek_kind() != Some(TokenKind::RBrace) {
            let field = self.expect_ident()?;
            self.expect(TokenKind::Colon)?;
            fields.push((field, self.parse_expr()?));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace)?;
        Some(fields)
    }

    fn parse_expr_list(&mut self, end_kind: TokenKind) -> Option<Vec<Expr>> {
        let mut args = Vec::new();
        if self.peek_kind() != Some(end_kind) {
            loop {
                args.push(self.parse_expr()?);
                if self.peek_kind() != Some(TokenKind::Comma) {
                    break;
                }
                self.bump();
            }
        }
        self.expect(end_kind)?;
        Some(args)
    }

    fn parse_derived_decl(&mut self) -> Option<DerivedDecl> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::Derived)?;
        let name = self.expect_ident()?;
        self.expect(TokenKind::Colon)?;
        let ty = self.parse_type()?;
        self.expect(TokenKind::Assign)?;
        let value = self.parse_expr()?;
        self.expect(TokenKind::Semi)?;

        Some(DerivedDecl {
            name,
            ty,
            value,
            span: self.span_from(node_start),
        })
    }

    fn parse_ambient_stmt(&mut self, widget: Option<(&str, u32)>) -> Option<AmbientStmt> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::Ambient)?;
        let name = self.expect_ident()?;
        self.expect(TokenKind::Colon)?;
        let ty = self.parse_type()?;
        self.expect(TokenKind::Assign)?;
        let value = self.parse_head()?;
        let body = self.parse_surface_body(widget)?;

        Some(AmbientStmt {
            name,
            ty,
            value,
            body,
            span: self.span_from(node_start),
        })
    }

    fn parse_when_block(&mut self, widget: Option<(&str, u32)>) -> Option<WhenBlock> {
        let node_start = self.current_span().start;
        self.expect(TokenKind::When)?;
        let condition = self.parse_head()?;
        let body = self.parse_surface_body(widget)?;

        Some(WhenBlock {
            condition,
            body,
            span: self.span_from(node_start),
        })
    }

    fn parse_element_expr(&mut self, node_start: u32, name: String) -> Option<ElementExpr> {
        let mut args = Vec::new();
        if self.eat(TokenKind::LParen) {
            while self.peek_kind() != Some(TokenKind::RParen) {
                if self.at_end() {
                    if self.probe_properties {
                        self.property_site = Some(PropertySite::Arguments {
                            widget: Some((name, node_start)),
                            named: args
                                .iter()
                                .filter_map(|arg| match arg {
                                    Expr::NamedArgument(name, _) => Some(name.clone()),
                                    _ => None,
                                })
                                .collect(),
                            positional: args
                                .iter()
                                .any(|arg| !matches!(arg, Expr::NamedArgument(..))),
                        });
                        return None;
                    }
                    break;
                }
                if self.peek_kind() == Some(TokenKind::Ident)
                    && self
                        .tokens
                        .get(self.position + 1)
                        .is_some_and(|t| t.kind == TokenKind::Colon)
                {
                    let name = self.expect_ident()?;
                    self.bump();
                    args.push(Expr::NamedArgument(name, Box::new(self.parse_expr()?)));
                } else {
                    args.push(self.parse_expr()?);
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RParen)?;
        }
        let style = if self
            .peek()
            .is_some_and(|t| t.kind == TokenKind::Ident && t.text == "style")
        {
            self.bump();
            let mut path = vec![self.expect_ident()?];
            while self.eat(TokenKind::Dot) {
                path.push(self.expect_ident()?);
            }
            Some(path)
        } else {
            None
        };

        let body = if self.peek_kind() == Some(TokenKind::LBrace) {
            Some(self.parse_surface_body(Some((&name, node_start)))?)
        } else {
            None
        };

        Some(ElementExpr {
            name,
            args,
            style,
            body,
            span: self.span_from(node_start),
        })
    }

    fn parse_block_part(&mut self, allow_tail: bool) -> Option<BlockPart> {
        let start = self.current_span().start;
        let stmt = match self.peek_kind() {
            Some(TokenKind::Vessel) => self.parse_vessel_stmt(),
            Some(TokenKind::Fossil) => self.parse_fossil_decl().map(Stmt::Fossil),
            Some(TokenKind::Return) => {
                self.bump();
                let value = if self.peek_kind() == Some(TokenKind::Semi) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.expect(TokenKind::Semi)?;
                Some(Stmt::Return(value))
            }
            Some(TokenKind::If) => {
                let value = self.parse_if_expr()?;
                return Some(self.control_flow_part(start, allow_tail, Stmt::If(value)));
            }
            Some(TokenKind::While) => self.parse_while_stmt().map(Stmt::While),
            Some(TokenKind::For) => self.parse_for_stmt().map(Stmt::For),
            Some(TokenKind::Match) => {
                let value = self.parse_match_expr()?;
                return Some(self.control_flow_part(start, allow_tail, Stmt::Match(value)));
            }
            Some(TokenKind::Break) => {
                self.bump();
                let value = if self.peek_kind() == Some(TokenKind::Semi) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.expect(TokenKind::Semi)?;
                Some(Stmt::Break(value))
            }
            Some(TokenKind::Continue) => {
                self.bump();
                self.expect(TokenKind::Semi)?;
                Some(Stmt::Continue)
            }
            _ => {
                let expr = self.parse_expr()?;
                if allow_tail && self.peek_kind() == Some(TokenKind::RBrace) {
                    return Some(BlockPart::Tail(Spanned {
                        node: expr,
                        span: self.span_from(start),
                    }));
                }
                self.expect(TokenKind::Semi)?;
                Some(Stmt::Expr(expr))
            }
        }?;
        Some(BlockPart::Statement(stmt))
    }

    fn control_flow_part(&mut self, start: u32, allow_tail: bool, stmt: Stmt) -> BlockPart {
        if self.eat(TokenKind::Semi) || !allow_tail || self.peek_kind() != Some(TokenKind::RBrace) {
            return BlockPart::Statement(stmt);
        }
        let node = match stmt {
            Stmt::If(value) => Expr::If(value),
            Stmt::Match(value) => Expr::Match(value),
            _ => return BlockPart::Statement(stmt),
        };
        BlockPart::Tail(Spanned {
            node,
            span: self.span_from(start),
        })
    }

    fn parse_if_expr(&mut self) -> Option<IfExpr> {
        self.nested(Self::parse_if_expr_inner)
    }

    fn parse_if_expr_inner(&mut self) -> Option<IfExpr> {
        self.expect(TokenKind::If)?;
        let condition = Box::new(self.parse_head()?);
        let then_block = self.parse_block(true)?;
        let else_branch = if self.peek_kind() == Some(TokenKind::Else) {
            self.bump();
            if self.peek_kind() == Some(TokenKind::If) {
                Some(Box::new(Expr::If(self.parse_if_expr()?)))
            } else {
                Some(Box::new(Expr::Block(self.parse_block(true)?)))
            }
        } else {
            None
        };

        Some(IfExpr {
            condition,
            then_block,
            else_branch,
        })
    }

    fn parse_while_stmt(&mut self) -> Option<WhileStmt> {
        self.expect(TokenKind::While)?;
        let condition = self.parse_head()?;
        let body = self.parse_block(false)?;
        Some(WhileStmt { condition, body })
    }

    fn parse_for_stmt(&mut self) -> Option<ForStmt> {
        self.expect(TokenKind::For)?;
        let binding = self.expect_ident()?;
        self.expect(TokenKind::In)?;
        let iterable = self.parse_head()?;
        let body = self.parse_block(false)?;
        Some(ForStmt {
            binding,
            iterable,
            body,
        })
    }

    fn parse_match_expr(&mut self) -> Option<MatchExpr> {
        self.expect(TokenKind::Match)?;
        let scrutinee = Box::new(self.parse_head()?);
        self.expect(TokenKind::LBrace)?;
        let mut arms = Vec::new();
        while self.peek_kind() != Some(TokenKind::RBrace) && !self.at_end() {
            if let Some(arm) = self.parse_arm() {
                arms.push(arm);
            } else {
                while !self.at_end() && self.peek_kind() != Some(TokenKind::RBrace) {
                    if self.eat(TokenKind::Comma) {
                        break;
                    }
                    self.bump();
                }
            }
        }
        self.expect(TokenKind::RBrace)?;
        Some(MatchExpr { scrutinee, arms })
    }

    fn parse_arm(&mut self) -> Option<Arm> {
        let start = self.current_span().start;
        let pattern = self.parse_pattern()?;
        self.expect(TokenKind::FatArrow)?;
        let body = if self.eat(TokenKind::Return) {
            Expr::Return(Box::new(self.parse_expr()?))
        } else {
            self.parse_expr()?
        };
        self.expect(TokenKind::Comma)?;
        Some(Arm {
            pattern,
            body,
            span: self.span_from(start),
        })
    }

    fn parse_pattern(&mut self) -> Option<Pattern> {
        self.nested(Self::parse_pattern_inner)
    }

    fn parse_pattern_fields(&mut self) -> Option<Vec<(String, Pattern)>> {
        let mut fields = Vec::new();
        while self.peek_kind() != Some(TokenKind::RBrace) && !self.at_end() {
            let name = self.expect_ident()?;
            let value = if self.eat(TokenKind::Colon) {
                self.parse_pattern()?
            } else {
                Pattern::Binding(name.clone())
            };
            fields.push((name, value));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace)?;
        Some(fields)
    }

    fn parse_pattern_inner(&mut self) -> Option<Pattern> {
        match self.peek_kind() {
            Some(TokenKind::Ident) => {
                let name = self.expect_ident()?;
                if name == "_" {
                    return Some(Pattern::Wildcard);
                }
                let mut path = vec![name];
                while self.eat(TokenKind::PathSep) {
                    path.push(self.expect_ident()?);
                }
                if self.eat(TokenKind::LBrace) {
                    self.parse_pattern_fields()
                        .map(|fields| Pattern::Struct(path, fields))
                } else if self.eat(TokenKind::LParen) {
                    let mut subpatterns = Vec::new();
                    while self.peek_kind() != Some(TokenKind::RParen) && !self.at_end() {
                        subpatterns.push(self.parse_pattern()?);
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(TokenKind::RParen)?;
                    Some(Pattern::Variant(path, subpatterns))
                } else if path.len() == 1 {
                    Some(Pattern::Ident(path.pop()?))
                } else {
                    Some(Pattern::Variant(path, Vec::new()))
                }
            }
            Some(
                TokenKind::Int
                | TokenKind::Float
                | TokenKind::Str
                | TokenKind::Char
                | TokenKind::True
                | TokenKind::False
                | TokenKind::Color,
            ) => {
                let expr = self.parse_primary_expr(false)?;
                Some(Pattern::Literal(expr))
            }
            Some(TokenKind::Minus) => {
                self.bump();
                if self.take_min_int() {
                    return Some(Pattern::Literal(Expr::Int(i64::MIN)));
                }
                if matches!(self.peek_kind(), Some(TokenKind::Int | TokenKind::Float)) {
                    let number = self.parse_primary_expr(false)?;
                    Some(Pattern::Literal(Expr::Unary(
                        UnaryOp::Neg,
                        Box::new(number),
                    )))
                } else {
                    self.error(
                        "E003",
                        "expected a number after `-` in a pattern",
                        None,
                        None,
                    );
                    None
                }
            }
            Some(TokenKind::LParen) => {
                self.bump();
                if self.eat(TokenKind::RParen) {
                    return Some(Pattern::Tuple(Vec::new()));
                }
                let first = self.parse_pattern()?;
                if self.peek_kind() == Some(TokenKind::Comma) {
                    let mut patterns = vec![first];
                    while self.peek_kind() == Some(TokenKind::Comma) {
                        self.bump();
                        if self.peek_kind() == Some(TokenKind::RParen) {
                            break;
                        }
                        patterns.push(self.parse_pattern()?);
                    }
                    self.expect(TokenKind::RParen)?;
                    Some(Pattern::Tuple(patterns))
                } else {
                    self.expect(TokenKind::RParen)?;
                    Some(first)
                }
            }
            _ => {
                self.error(
                    "E003",
                    "expected a pattern",
                    Some("patterns are identifiers, literals, tuples, or `_`"),
                    Some("write something like `x`, `42`, or `(a, b)`"),
                );
                None
            }
        }
    }
}
