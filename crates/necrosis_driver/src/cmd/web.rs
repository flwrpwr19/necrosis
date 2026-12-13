use std::fs;
use std::io::{self, Write};
use std::path::Path;

use necrosis_diags::{FileId, Lesion, Renderer, Severity, SourceMap};
use necrosis_resolve::query::Database;
use necrosis_resolve::Resolved;
use necrosis_web::{Options, PreviewEmitter, WebError};
use std::sync::Arc;

use super::{
    at_path,
    build::root_path,
    check::{check_with_database, Mode},
    manifest,
};

pub(crate) fn compile(path: &Path, selected: Option<&str>, color: bool) -> io::Result<bool> {
    let Some(html) = Preview::default().build(path, selected, color, &mut Database::default())?
    else {
        return Ok(false);
    };
    let root = root_path(path);
    let folder = root.join("target/web");
    let destination = folder.join("index.html");
    fs::create_dir_all(&folder).map_err(|error| at_path(&folder, &error))?;
    let mut output =
        tempfile::NamedTempFile::new_in(&folder).map_err(|error| at_path(&folder, &error))?;
    output
        .write_all(html.as_bytes())
        .map_err(|error| at_path(&destination, &error))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        output
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o644))
            .map_err(|error| at_path(&destination, &error))?;
    }
    output
        .persist(&destination)
        .map_err(|error| at_path(&destination, &error.error))?;
    println!("Built {}", destination.display());
    Ok(true)
}

#[derive(Default)]
pub(super) struct Preview {
    emitter: PreviewEmitter,
    plans: necrosis_react::PlanCache,
    checked: Option<CheckedWeb>,
}

struct CheckedWeb {
    web_entry: Option<FileId>,
    project_file_count: usize,
    resolved: Arc<Resolved>,
    sources: SourceMap,
    plans: Vec<Arc<necrosis_react::SurfacePlan>>,
    options: Options,
}

impl Preview {
    pub fn build(
        &mut self,
        path: &Path,
        selected: Option<&str>,
        color: bool,
        database: &mut Database,
    ) -> io::Result<Option<String>> {
        self.emitter.clear_styles();
        self.checked = None;
        let options = manifest::load_web(root_path(path))?;
        let checked = check_with_database(path, color, Mode::Web, database)?;
        let Some((analysis, sources)) = checked.analysis else {
            return Ok(None);
        };
        let plans = self
            .plans
            .lower(&analysis.resolved, &analysis.inferred)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "surface lowering failed"))?;
        let entry_path = path.join("web/main.nc");
        let web_entry = analysis
            .resolved
            .tomes
            .iter()
            .map(|(id, _)| *id)
            .find(|&id| Path::new(sources.name(id)) == entry_path);
        let checked = CheckedWeb {
            web_entry,
            project_file_count: checked.project_file_count,
            resolved: analysis.resolved,
            sources,
            plans,
            options,
        };
        match checked.emit(&self.emitter, selected) {
            Ok(html) => {
                self.checked = Some(checked);
                Ok(Some(html))
            }
            Err(error) => {
                report_error(error, &checked.sources, color);
                Ok(None)
            }
        }
    }

    pub fn styles(
        &mut self,
        changes: &[(FileId, &Path)],
        selected: Option<&str>,
        database: &mut Database,
    ) -> Option<String> {
        let checked = self.checked.as_ref()?;
        for (file, path) in changes {
            let (_, original) = checked.resolved.tomes.iter().find(|(id, _)| id == file)?;
            let old_text = checked.sources.text(*file);
            let current_text = fs::read_to_string(path).ok()?;
            u32::try_from(current_text.len()).ok()?;
            database.set_source(*file, &current_text);
            let current = database.parse(*file)?;
            if !self
                .emitter
                .update_styles(original, old_text, &current, &current_text)
            {
                return None;
            }
        }
        checked.emit(&self.emitter, selected).ok()
    }
}

impl CheckedWeb {
    fn emit(&self, emitter: &PreviewEmitter, selected: Option<&str>) -> Result<String, WebError> {
        emitter.emit_project(
            &self.resolved,
            selected,
            self.options,
            &self.plans,
            |file| match (selected, self.web_entry) {
                (None, Some(entry)) => file == entry,
                _ => (file.0 as usize) < self.project_file_count,
            },
        )
    }
}

fn report_error(error: WebError, sources: &SourceMap, color: bool) {
    if let Some(span) = error.span {
        let lesion = Lesion {
            severity: Severity::Error,
            code: "E408".into(),
            span,
            message: error.message,
            cause: None,
            reckoning: Vec::new(),
            prognosis: None,
        };
        eprintln!("{}", Renderer { color }.render(sources, &[lesion]));
    } else {
        eprintln!("ERROR [lesion: E408]\n  {}", error.message);
    }
}
