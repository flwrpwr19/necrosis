use semver::Version;
use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use toml_edit::{value, ArrayOfTables, DocumentMut, Item, Table};

use crate::{error, git, manifest, Package, Result};

pub(crate) type Pins = BTreeMap<String, Package>;

pub(crate) fn read(file: &Path, cache: &Path) -> Result<Pins> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Pins::new()),
        Err(e) => return Err(error(file, e)),
    };
    let doc: DocumentMut = text.parse().map_err(|e| error(file, e))?;
    if doc.get("version").and_then(Item::as_integer) != Some(1) {
        return Err(error(file, "unsupported lockfile version"));
    }
    let mut pins = Pins::new();
    if let Some(packages) = doc.get("package") {
        for table in packages
            .as_array_of_tables()
            .ok_or_else(|| error(file, "expected [[package]]"))?
        {
            let get = |s| {
                table
                    .get(s)
                    .and_then(Item::as_str)
                    .ok_or_else(|| error(file, format!("missing package.{s}")))
            };
            let name = get("name")?.to_owned();
            let rev = get("rev")?;
            let version = get("version")?;
            if !git::revision(rev) || Version::parse(version).is_err() {
                return Err(error(
                    file,
                    format!("invalid revision or version for {name}"),
                ));
            }
            let pkg = Package {
                name: name.clone(),
                version: version.into(),
                git: manifest::source(get("git")?, file.parent())?,
                rev: rev.into(),
                root: cache.join(rev),
            };
            if pins.insert(name.clone(), pkg).is_some() {
                return Err(error(file, format!("duplicate package {name}")));
            }
        }
    }
    Ok(pins)
}

fn portable_source(root: &Path, source: &str) -> String {
    let path = Path::new(source);
    if !path.is_absolute() {
        return source.to_owned();
    }
    for (levels, ancestor) in root.ancestors().enumerate() {
        if let Ok(rest) = path.strip_prefix(ancestor) {
            let mut relative = PathBuf::from(".");
            for _ in 0..levels {
                relative.push("..");
            }
            relative.push(rest);
            return relative.to_string_lossy().into_owned();
        }
    }
    source.to_owned()
}

pub(crate) fn render(root: &Path, pins: &Pins) -> String {
    let mut doc = DocumentMut::new();
    doc["version"] = value(1);
    let mut tables = ArrayOfTables::new();
    for pin in pins.values() {
        let mut t = Table::new();
        for (key, data) in [
            ("name", &pin.name),
            ("version", &pin.version),
            ("git", &portable_source(root, &pin.git)),
            ("rev", &pin.rev),
        ] {
            t[key] = value(data.as_str());
        }
        tables.push(t);
    }
    doc["package"] = Item::ArrayOfTables(tables);
    doc.to_string()
}

pub(crate) struct Edit {
    file: PathBuf,
    temp: Option<tempfile::NamedTempFile>,
}

impl Edit {
    pub(crate) fn prepare(file: &Path, content: &str) -> Result<Self> {
        let mut edit = Self {
            file: file.to_owned(),
            temp: None,
        };
        match fs::read_to_string(file) {
            Ok(previous) if previous == content => return Ok(edit),
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(error(file, e)),
            _ => (),
        }
        let mut temp = tempfile::NamedTempFile::new_in(file.parent().unwrap_or(Path::new(".")))
            .map_err(|e| error(file, e))?;
        if let Ok(meta) = fs::metadata(file) {
            temp.as_file()
                .set_permissions(meta.permissions())
                .map_err(|e| error(file, e))?;
        }
        temp.write_all(content.as_bytes())
            .map_err(|e| error(file, e))?;
        edit.temp = Some(temp);
        Ok(edit)
    }

    pub(crate) fn publish(self) -> Result<()> {
        if let Some(temp) = self.temp {
            temp.persist(&self.file).map_err(|e| error(&self.file, e))?;
        }
        Ok(())
    }
}

// Keep the descriptor open for the transaction. The OS releases the lock on exit.
pub(crate) fn acquire(path: &Path) -> Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    let file = options.open(path).map_err(|e| error(path, e))?;
    #[cfg(unix)]
    rustix::fs::flock(&file, rustix::fs::FlockOperation::LockExclusive)
        .map_err(|e| error(path, e))?;
    Ok(file)
}
