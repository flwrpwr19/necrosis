//! Static HTML and CSS lowering for checked Necrosis surfaces.

mod css;
mod islands;
mod matching;
mod motion;
mod render;
mod strings;
mod transfusion;
mod value;

/// Browser module for hosting the emitted island protocol.
pub const ISLAND_BOOT: &str = islands::BOOT;

use std::borrow::Borrow;
use std::cell::Cell;
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

use necrosis_diags::{FileId, Span};
use necrosis_resolve::{Resolved, SymbolId, Target};
use necrosis_syntax::{Expr, ParseResult, RiteDecl, Stmt, SurfaceDecl, TokenDecl, TomeItem};

#[derive(Debug)]
pub struct WebError {
    pub span: Option<Span>,
    pub message: String,
}

impl WebError {
    fn at(span: Span, message: impl Into<String>) -> Self {
        Self {
            span: Some(span),
            message: message.into(),
        }
    }
}

type Site = (u32, u32, u32);

fn site(span: Span) -> Site {
    (span.file.0, span.start, span.end)
}

fn path(expr: &Expr) -> Option<&[String]> {
    match expr {
        Expr::Ident(name) => Some(std::slice::from_ref(name)),
        Expr::Path(path) => Some(path),
        _ => None,
    }
}

struct Program<'a> {
    resolved: &'a Resolved,
    surfaces: BTreeMap<Site, &'a SurfaceDecl>,
    tokens: BTreeMap<Site, &'a TokenDecl>,
    rites: BTreeMap<Site, &'a RiteDecl>,
    names: BTreeMap<Site, BTreeMap<&'a [String], Target>>,
    mains: Vec<&'a RiteDecl>,
    call_depth: Cell<usize>,
    calls: Cell<usize>,
    pulses: Cell<usize>,
    mount: Cell<u64>,
    modules: &'a islands::Modules,
    styles: &'a transfusion::Styles,
}

impl<'a> Program<'a> {
    fn new(resolved: &'a Resolved, preview: &'a PreviewEmitter) -> Self {
        let mut program = Self {
            resolved,
            surfaces: BTreeMap::new(),
            tokens: BTreeMap::new(),
            rites: BTreeMap::new(),
            names: BTreeMap::new(),
            mains: Vec::new(),
            call_depth: Cell::new(0),
            calls: Cell::new(0),
            pulses: Cell::new(0),
            mount: Cell::new(0),
            modules: &preview.modules,
            styles: &preview.styles,
        };
        for (_, parsed) in &resolved.tomes {
            for item in &parsed.tome.items {
                let mut node = &item.node;
                while let TomeItem::Expose(inner) = node {
                    node = &inner.node;
                }
                match node {
                    TomeItem::Surface(surface) => {
                        program.surfaces.insert(site(item.span), surface);
                    }
                    TomeItem::Token(token) => {
                        program
                            .tokens
                            .insert(site(item.span), program.styles.token(token.span, token));
                    }
                    TomeItem::Rite(rite) => {
                        program.rites.insert(site(item.span), rite);
                        if rite.name == "main" {
                            program.mains.push(rite);
                        }
                    }
                    _ => {}
                }
            }
        }
        for reference in &resolved.references {
            program
                .names
                .entry(site(reference.span))
                .or_default()
                .entry(&reference.path)
                .or_insert(reference.target);
        }
        program
    }

    fn enter_mount(&self, surface: &SurfaceDecl, args: &[Expr]) -> u64 {
        // A location-independent signature keeps repeated constructors with
        // different arguments identifiable when siblings move or disappear.
        let mut hash = DefaultHasher::new();
        self.mount.get().hash(&mut hash);
        surface.name.hash(&mut hash);
        format!("{args:?}").hash(&mut hash);
        self.mount.replace(hash.finish())
    }

    fn target(&self, path: &[String], span: Span) -> Option<Target> {
        self.names.get(&site(span))?.get(path).copied()
    }

    fn rite(&self, id: SymbolId) -> Option<&'a RiteDecl> {
        let definition = self.resolved.definitions.get(id.0)?;
        self.rites.get(&site(definition.span)).copied()
    }

    fn declaration(&self, path: &[String], span: Span) -> Option<Span> {
        let Target::Symbol(id) = self.target(path, span)? else {
            return None;
        };
        Some(self.resolved.definitions[id.0].span)
    }

    fn token(&self, name: &str, span: Span) -> Result<(Span, &'a TokenDecl), WebError> {
        let key = self
            .declaration(&[format!("token.{name}")], span)
            .ok_or_else(|| WebError::at(span, format!("unresolved design token `{name}`")))?;
        let token = self.tokens.get(&site(key)).ok_or_else(|| {
            WebError::at(
                span,
                format!("missing declaration of design token `{name}`"),
            )
        })?;
        Ok((key, token))
    }

    fn entry(
        &self,
        selected: Option<&str>,
        project_file: impl Fn(FileId) -> bool,
    ) -> Result<(&'a SurfaceDecl, &'a [Expr], Span), WebError> {
        if selected.is_none() {
            let mut mains = self
                .mains
                .iter()
                .filter(|rite| project_file(rite.span.file));
            if let Some(rite) = mains.next() {
                if mains.next().is_some() {
                    return Err(WebError {
                        span: None,
                        message: "several rites named main; select a web root with --surface"
                            .into(),
                    });
                }
                return self.main_entry(rite);
            }
        }
        let mut candidates = self.surfaces.values().copied().filter(|surface| {
            project_file(surface.span.file)
                && surface.params.is_empty()
                && selected.map_or(true, |name| name == surface.name)
        });
        match (candidates.next(), candidates.next()) {
            (Some(surface), None) => Ok((surface, &[], surface.span)),
            _ => Err(WebError {
                span: None,
                message: "select one zero-argument web root with --surface, or call ui::show once in main".into(),
            }),
        }
    }

    fn main_entry(
        &self,
        rite: &'a RiteDecl,
    ) -> Result<(&'a SurfaceDecl, &'a [Expr], Span), WebError> {
        let bad_main = || {
            WebError::at(
                rite.span,
                "static web main must consist of one ui::show call",
            )
        };
        if !rite.params.is_empty() || !rite.generics.is_empty() {
            return Err(bad_main());
        }
        let block = rite.body.as_ref().ok_or_else(bad_main)?;
        let (call, span) = match (block.stmts.as_slice(), block.tail.as_deref()) {
            ([stmt], None) if matches!(stmt.node, Stmt::Expr(_)) => {
                let Stmt::Expr(expr) = &stmt.node else {
                    return Err(bad_main());
                };
                (expr, stmt.span)
            }
            ([], Some(tail)) => (&tail.node, tail.span),
            _ => return Err(bad_main()),
        };
        let Expr::Call(show, args) = call else {
            return Err(bad_main());
        };
        let [root] = args.as_slice() else {
            return Err(bad_main());
        };
        if path(show).and_then(|path| self.target(path, span)) != Some(Target::Builtin("ui::show"))
        {
            return Err(bad_main());
        }
        let (root, args) = match root {
            Expr::Call(root, args) => (root.as_ref(), args.as_slice()),
            root => (root, [].as_slice()),
        };
        let surface = path(root)
            .and_then(|path| self.declaration(path, span))
            .and_then(|declaration| self.surfaces.get(&site(declaration)).copied())
            .ok_or_else(|| WebError::at(span, "ui::show needs a statically named surface"))?;
        Ok((surface, args, span))
    }
}

/// Options for the static web emitter.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Fall back to media queries for viewport rules when CSS containers are unavailable.
    pub media_query_fallback: bool,
}

/// Render a checked program as a self-contained HTML document.
///
/// # Errors
/// Reports missing or ambiguous entry surfaces and unsupported static expressions.
pub fn emit(resolved: &Resolved, selected: Option<&str>) -> Result<String, WebError> {
    emit_with_options(resolved, selected, Options::default())
}

/// Render a checked program using the given web options.
///
/// # Errors
/// Reports missing or ambiguous entry surfaces and unsupported static expressions.
pub fn emit_with_options(
    resolved: &Resolved,
    selected: Option<&str>,
    options: Options,
) -> Result<String, WebError> {
    emit_with_plans(resolved, selected, options, &[])
}

/// Render with typed reactivity plans to validate interactive regions.
///
/// # Errors
/// Reports unsupported static expressions and interactive regions the
/// island backend cannot update.
pub fn emit_with_plans(
    resolved: &Resolved,
    selected: Option<&str>,
    options: Options,
    plans: &[necrosis_react::SurfacePlan],
) -> Result<String, WebError> {
    PreviewEmitter::default().emit(resolved, selected, options, plans)
}

/// Holds the compiled modules and stylesheet edits for a live web preview.
#[derive(Default)]
pub struct PreviewEmitter {
    modules: islands::Modules,
    styles: transfusion::Styles,
}

impl PreviewEmitter {
    /// Reapply a file's style literals to the last fully checked source.
    /// Returns false when the edited syntax needs to be resolved and checked again.
    pub fn update_styles(
        &mut self,
        old: &ParseResult,
        old_text: &str,
        new: &ParseResult,
        new_text: &str,
    ) -> bool {
        new.lesions.is_empty() && self.styles.update(&old.tome, old_text, &new.tome, new_text)
    }

    /// Discard style overlays when switching to newly checked inputs.
    pub fn clear_styles(&mut self) {
        self.styles = transfusion::Styles::default();
    }

    /// Emit a checked program, reusing previously compiled matching Wasm modules.
    /// # Errors
    /// Reports unsupported static expressions or reactive regions.
    pub fn emit(
        &self,
        resolved: &Resolved,
        selected: Option<&str>,
        options: Options,
        plans: &[impl Borrow<necrosis_react::SurfacePlan>],
    ) -> Result<String, WebError> {
        self.emit_project(resolved, selected, options, plans, |_| true)
    }

    /// Select the entry point from project files while rendering with all dependencies.
    /// # Errors
    /// Reports missing or ambiguous entry points and unsupported surface content.
    pub fn emit_project(
        &self,
        resolved: &Resolved,
        selected: Option<&str>,
        options: Options,
        plans: &[impl Borrow<necrosis_react::SurfacePlan>],
        project_file: impl Fn(FileId) -> bool,
    ) -> Result<String, WebError> {
        let program = Program::new(resolved, self);
        let (surface, args, span) = program.entry(selected, project_file)?;
        render::document(&program, surface, args, span, options, plans)
    }
}

/// Render a checked declaration for a pathology page. Surface arguments use
/// example values and token samples share the surface renderer's CSS lowering.
///
/// # Errors
/// Reports declaration kinds or values the web backend cannot preview.
pub fn documentation_preview(
    resolved: &Resolved,
    declaration: Span,
    options: Options,
    plans: &[necrosis_react::SurfacePlan],
) -> Result<String, WebError> {
    let emitter = PreviewEmitter::default();
    let program = Program::new(resolved, &emitter);
    if let Some(surface) = program.surfaces.get(&site(declaration)) {
        if let [main] = program.mains.as_slice() {
            if let Ok((root, args, span)) = program.main_entry(main) {
                if root.span == surface.span {
                    return render::document(&program, root, args, span, options, plans);
                }
            }
        }
        let args = surface
            .params
            .iter()
            .map(sample_argument)
            .collect::<Result<Vec<_>, _>>()?;
        return render::document(&program, surface, &args, surface.span, options, plans);
    }
    let token = program
        .tokens
        .get(&site(declaration))
        .ok_or_else(|| WebError::at(declaration, "no web preview for this declaration"))?;
    let base = value::evaluate(
        &program,
        &token.value,
        &value::Environment::default(),
        declaration,
    )?;
    let (property, sample, base_css) = match base.clone().payload() {
        value::Value::Color(_) => ("background", "", "min-height:3rem"),
        value::Value::Length(_) => ("width", "", "height:1rem;background-color:currentColor"),
        value::Value::Record(_) => ("font", "The quick brown fox", ""),
        _ => {
            return Err(WebError::at(
                declaration,
                "no visual sample for this token type",
            ))
        }
    };
    let mut sheet = css::Sheet::new(false);
    let styles = sheet.value_styles(
        &program,
        property,
        value::Value::Token {
            declaration,
            base: Box::new(base),
            varies: !token.variants.is_empty(),
        },
        &value::Environment::default(),
        declaration,
    )?;
    let class = sheet.class(&styles, &[], false, false).unwrap_or_default();
    Ok(format!("<!doctype html><html lang='en'><meta charset='utf-8'><title>Token sample</title><style>{}</style><div class='{class}' style='{base_css}'>{sample}</div></html>", sheet.finish()))
}

fn sample_argument(param: &necrosis_syntax::Param) -> Result<Expr, WebError> {
    use necrosis_syntax::{Block, Type};
    if let Type::Named { path, args } = &param.ty {
        if let [name] = path.as_slice() {
            match (name.as_str(), args.as_slice()) {
                ("str", []) => return Ok(Expr::Str(param.name.clone())),
                ("int", []) => return Ok(Expr::Int(1)),
                ("bool", []) => return Ok(Expr::Bool(false)),
                ("float", []) => return Ok(Expr::Float(1.0)),
                _ => {}
            }
        }
    }
    if let Type::Fn { params, ret } = &param.ty {
        let void = ret.as_deref().map_or(true, |ty| {
            matches!(ty, Type::Named {path, ..} if path == &["void"]) || *ty == Type::Unit
        });
        if params.is_empty() && void {
            return Ok(Expr::Closure(
                vec![],
                Block {
                    stmts: vec![],
                    tail: None,
                    span: param.span,
                },
            ));
        }
    }
    Err(WebError::at(
        param.span,
        format!("provide an example value for parameter {}", param.name),
    ))
}
