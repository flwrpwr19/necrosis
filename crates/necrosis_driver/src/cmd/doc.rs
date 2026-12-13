use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use necrosis_diags::{Renderer, SourceMap};
use necrosis_resolve::query::Database;
use necrosis_syntax::{lex, Token, TokenKind, TomeItem};

use super::{at_path, build::root_path, check, manifest};

/// Generate an index and one reference page per checked tome.
pub(crate) fn generate(path: &Path, color: bool) -> io::Result<Option<PathBuf>> {
    let standard = path == Path::new("std") && !path.exists();
    let checked = if standard {
        let mut sources = SourceMap::new();
        let mut db = Database::default();
        let modules = super::stdlib::all(&mut sources, &mut db);
        match necrosis_check::analyze(&mut db, &modules) {
            Ok(checked) => Some((
                checked,
                sources,
                modules.iter().map(|m| m.path.join("::")).collect(),
            )),
            Err(report) => {
                eprintln!("{}", Renderer { color }.render(&sources, &report.lesions));
                None
            }
        }
    } else {
        let checked = check::check(path, color, check::Mode::Web)?;
        checked
            .analysis
            .map(|(analysis, sources)| (analysis, sources, checked.module_names))
    };
    let Some((analysis, sources, names)) = checked else {
        return Ok(None);
    };
    let root = if standard {
        Path::new(".")
    } else {
        root_path(path)
    };
    let options = if standard {
        necrosis_web::Options::default()
    } else {
        manifest::load_web(root)?
    };
    let folder = root.join("target/doc");
    fs::create_dir_all(&folder).map_err(|error| at_path(&folder, &error))?;
    let generation = tempfile::Builder::new()
        .prefix("pages-")
        .tempdir_in(&folder)?;
    let name = generation.path().file_name().unwrap().to_string_lossy();
    write_assets(generation.path())?;
    let index = render(
        &analysis,
        &sources,
        &names,
        options,
        generation.path(),
        &name,
    )?;
    let destination = folder.join("index.html");
    let previous = match fs::read_to_string(&destination) {
        Ok(index) => previous_generation(&index).map(str::to_owned),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(at_path(&destination, &e)),
    };
    let mut published = tempfile::NamedTempFile::new_in(&folder)?;
    std::io::Write::write_all(&mut published, index.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        published
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o644))?;
        fs::set_permissions(generation.path(), fs::Permissions::from_mode(0o755))?;
    }
    published
        .persist(&destination)
        .map_err(|e| at_path(&destination, &e.error))?;
    let _published_folder = generation.into_path();
    if let Some(previous) = previous {
        match fs::remove_dir_all(folder.join(previous)) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    Ok(Some(destination))
}

// Only remove directories whose generated name is recorded in our own index.
fn previous_generation(index: &str) -> Option<&str> {
    let name = index
        .strip_prefix("<!--necrosis-doc ")?
        .split_once("-->")?
        .0;
    let suffix = name.strip_prefix("pages-")?;
    (suffix.len() == 6 && suffix.bytes().all(|c| c.is_ascii_alphanumeric())).then_some(name)
}

fn render(
    analysis: &necrosis_check::Analysis,
    sources: &SourceMap,
    names: &[String],
    options: necrosis_web::Options,
    folder: &Path,
    generation: &str,
) -> io::Result<String> {
    let plans = necrosis_react::lower(&analysis.resolved, &analysis.inferred)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "surface lowering failed"))?;
    let mut index = format!(
        "<!--necrosis-doc {generation}-->{}",
        page("Pathology", Some(generation))
    );
    for (file, parsed) in &analysis.resolved.tomes {
        let tome = &names[file.0 as usize];
        let source = sources.text(*file);
        let tokens = lex(*file, source).tokens;
        let filename = format!("tome-{}.html", file.0);
        let mut reference = page(tome, None);
        let _ = write!(
            index,
            "<section><h2><a href='{generation}/{filename}'>{}</a></h2><ul>",
            escape(tome)
        );
        for item in &parsed.tome.items {
            let docs = doc_comments(source, &tokens, item.span.start);
            let (node, exposed) = match &item.node {
                TomeItem::Expose(inner) => (&inner.node, true),
                node => (node, false),
            };
            if !exposed
                && docs.is_empty()
                && !matches!(node, TomeItem::Surface(_) | TomeItem::Token(_))
            {
                continue;
            }
            let Some(name) = symbol_name(node) else {
                continue;
            };
            let id = item.span.start;
            let name = escape(&name);
            let _ = write!(
                index,
                "<li><a href='{generation}/{filename}#s{id}'>{name}</a></li>"
            );
            let _ = write!(reference, "<section id='s{id}'><h2>{name}</h2>");
            let end = signature_end(node, item.span.end);
            let signature = source[id as usize..end as usize].trim_end();
            let _ = write!(
                reference,
                "<pre tabindex='0'><code>{}</code></pre>",
                escape(signature)
            );
            if !docs.is_empty() {
                let _ = write!(reference, "<p class='docs'>{}</p>", escape(&docs));
            }
            if matches!(node, TomeItem::Surface(_) | TomeItem::Token(_)) {
                match necrosis_web::documentation_preview(
                    &analysis.resolved,
                    item.span,
                    options,
                    &plans,
                ) {
                    Ok(preview) => {
                        let preview_file = format!("preview-{}-{id}.html", file.0);
                        save(&folder.join(&preview_file), preview)?;
                        let _ = write!(reference, "<iframe loading='lazy' sandbox='allow-scripts' title='{name} preview' src='{preview_file}'></iframe>");
                    }
                    Err(error) => {
                        let _ = write!(
                            reference,
                            "<p>Preview unavailable. {}</p>",
                            escape(&error.message)
                        );
                    }
                }
            }
            reference.push_str("</section>");
        }
        index.push_str("</ul></section>");
        reference.push_str("</main></html>");
        save(&folder.join(filename), reference)?;
    }
    index.push_str("</main></html>");
    Ok(index)
}

fn symbol_name(node: &TomeItem) -> Option<String> {
    Some(match node {
        TomeItem::Rite(item) | TomeItem::ExternC(item) | TomeItem::Culture(item) => {
            item.name.clone()
        }
        TomeItem::Tissue(item) => item.name.clone(),
        TomeItem::Enum(item) => item.name.clone(),
        TomeItem::TypeAlias(item) => item.name.clone(),
        TomeItem::Graft(item) => item.name.clone(),
        TomeItem::GraftStmt(item) => item.alias.as_ref().or_else(|| item.path.last())?.clone(),
        TomeItem::Token(item) => item.path.join("."),
        TomeItem::Surface(item) => item.name.clone(),
        TomeItem::Fossil(item) => item.name.clone(),
        TomeItem::Vessel(item) => item.name.clone(),
        _ => return None,
    })
}

pub(super) fn signature_end(node: &TomeItem, end: u32) -> u32 {
    match node {
        TomeItem::Surface(surface) => surface.body.span.start,
        TomeItem::Rite(rite) | TomeItem::ExternC(rite) | TomeItem::Culture(rite) => {
            rite.body.as_ref().map_or(end, |body| body.span.start)
        }
        _ => end,
    }
}

pub(super) fn doc_comments(source: &str, tokens: &[Token], start: u32) -> String {
    let first = tokens.partition_point(|token| token.span.start < start);
    let mut end = start;
    let mut lines = Vec::new();
    for token in tokens[..first].iter().rev() {
        if token.kind != TokenKind::Doc {
            break;
        }
        let gap = &source[token.span.end as usize..end as usize];
        if !gap.trim().is_empty() || gap.bytes().filter(|&ch| ch == b'\n').count() > 1 {
            break;
        }
        lines.push(token.text.as_str());
        end = token.span.start;
    }
    lines.reverse();
    lines.join("\n")
}

fn write_assets(folder: &Path) -> io::Result<()> {
    for (name, bytes) in [
        (
            "pathology.css",
            include_bytes!("../../templates/pathology.css").as_slice(),
        ),
        (
            "specimen.png",
            include_bytes!("../../../../website/assets/necrosis-specimen.png").as_slice(),
        ),
        (
            "pixelify-sans.woff2",
            include_bytes!("../../../../website/assets/pixelify-sans.woff2").as_slice(),
        ),
        (
            "pixelify-license.txt",
            include_bytes!("../../../../website/assets/pixelify-license.txt").as_slice(),
        ),
    ] {
        let path = folder.join(name);
        fs::write(&path, bytes).map_err(|e| at_path(&path, &e))?;
    }
    Ok(())
}

fn page(title: &str, generation: Option<&str>) -> String {
    let title = escape(title);
    let stylesheet = generation.map_or_else(
        || "pathology.css".into(),
        |dir| format!("{dir}/pathology.css"),
    );
    let (class, nav) = if generation.is_some() {
        ("tomes", "")
    } else {
        (
            "reference",
            "<nav><a href='../index.html'>All tomes</a></nav>",
        )
    };
    format!("<!doctype html><html lang='en'><meta charset='utf-8'><meta name='viewport' content='width=device-width, initial-scale=1'><title>{title} · Necrosis</title><link rel='stylesheet' href='{stylesheet}'><header><span class='brand'>Necrosis</span>{nav}</header><main class='{class}'><h1>{title}</h1>")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn save(path: &Path, content: String) -> io::Result<()> {
    fs::write(path, content).map_err(|error| at_path(path, &error))
}
