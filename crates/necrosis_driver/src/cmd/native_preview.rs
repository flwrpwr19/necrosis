use std::{io, path::Path};

#[cfg(not(feature = "native-preview"))]
pub(crate) fn open(
    _: &Path,
    _: Option<&str>,
    _: &[String],
    _: bool,
    _: bool,
    _: Option<(Option<&str>, u16)>,
) -> io::Result<bool> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "build the driver with --features native-preview",
    ))
}

#[cfg(feature = "native-preview")]
pub(crate) fn open(
    path: &Path,
    surface: Option<&str>,
    pulses: &[String],
    color: bool,
    no_open: bool,
    web: Option<(Option<&str>, u16)>,
) -> io::Result<bool> {
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        thread,
        time::Duration,
    };

    use necrosis_ui_gpu::{TextStyle, TextSystem};

    let name = surface.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "native preview requires --surface",
        )
    })?;
    let initial = pulses
        .iter()
        .map(|pulse| parse_pulse(pulse))
        .collect::<io::Result<Vec<_>>>()?;
    let mut watch = Session::new(path, name, color, initial);
    let Some(view) = watch.build(true)? else {
        return Ok(false);
    };
    if no_open && web.is_none() {
        println!("Native surface {name} mounted successfully");
        return Ok(true);
    }

    let web = web
        .map(|(root, port)| super::watch::bind(port).map(|listener| (root, listener)))
        .transpose()?;
    let stop = AtomicBool::new(false);
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::scope(|scope| {
        let stop_signal = &stop;
        let browser = if let Some((root, listener)) = web {
            let (ready, startup) = mpsc::channel();
            let browser = scope.spawn(move || {
                let session = super::watch::WebSession::prepare(path, root, color, listener);
                if !session.has_page() {
                    return Err(io::Error::new(io::ErrorKind::InvalidInput,
                        "could not build the initial web preview; select a zero-argument root with --web-surface or supply ui::show in main"));
                }
                if ready.send(()).is_err() { return Ok(()); }
                let result = session.run(!no_open, || stop_signal.load(Ordering::Acquire));
                if let Err(error) = &result {
                    eprintln!("Web preview stopped: {error}");
                }
                result
            });
            if startup.recv().is_err() {
                return join_browser(browser).map(|()| false);
            }
            Some(browser)
        } else {
            None
        };
        let worker = scope.spawn(move || {
            while !stop_signal.load(Ordering::Acquire) {
                if let Some(next) = watch.poll() {
                    if sender.send(next).is_err() {
                        break;
                    }
                }
                thread::park_timeout(Duration::from_millis(100));
            }
        });
        let result = view.show_live(
            name,
            TextSystem::with_system_fonts(),
            TextStyle {
                family: "sans-serif",
                font_size: 16.0,
                line_height: 24.0,
                color: [240, 242, 246, 255],
            },
            || receiver.try_iter().last(),
        );
        stop.store(true, Ordering::Release);
        drop(receiver);
        worker.thread().unpark();
        let shutdown = browser.map(join_browser).transpose();
        result.map_err(|error| as_io(error.as_ref()))?;
        shutdown?;
        Ok(true)
    })
}

#[cfg(feature = "native-preview")]
fn join_browser(worker: std::thread::ScopedJoinHandle<'_, io::Result<()>>) -> io::Result<()> {
    worker
        .join()
        .map_err(|_| io::Error::other("web preview worker panicked"))?
}

#[cfg(feature = "native-preview")]
struct Session<'a> {
    path: &'a Path,
    name: &'a str,
    color: bool,
    initial: Vec<(&'a str, necrosis_ui_gpu::PulseValue)>,
    files: super::watch::Files,
    database: necrosis_resolve::query::Database,
}

#[cfg(feature = "native-preview")]
impl<'a> Session<'a> {
    fn new(
        path: &'a Path,
        name: &'a str,
        color: bool,
        initial: Vec<(&'a str, necrosis_ui_gpu::PulseValue)>,
    ) -> Self {
        Self {
            path,
            name,
            color,
            initial,
            files: super::watch::snapshot(path),
            database: necrosis_resolve::query::Database::default(),
        }
    }

    fn build(&mut self, strict: bool) -> io::Result<Option<necrosis_ui_gpu::NativeSurface>> {
        let checked = super::check::check_with_database(
            self.path,
            self.color,
            super::check::Mode::Web,
            &mut self.database,
        )?;
        let Some((analysis, _)) = checked.analysis else {
            return Ok(None);
        };
        let program = necrosis_ui_gpu::NativeProgram::lower(&analysis, self.name)
            .map_err(|error| as_io(error.as_ref()))?;
        let view = program
            .mount_preview(self.initial.iter().cloned(), strict)
            .map_err(|error| as_io(error.as_ref()))?;
        Ok(Some(view))
    }

    fn poll(&mut self) -> Option<necrosis_ui_gpu::NativeSurface> {
        let current = super::watch::snapshot(self.path);
        if current == self.files {
            return None;
        }
        if !self
            .files
            .iter()
            .map(|(path, _)| path)
            .eq(current.iter().map(|(path, _)| path))
        {
            self.database = necrosis_resolve::query::Database::default();
        }
        self.files = current;
        match self.build(false) {
            Ok(replacement) => replacement,
            Err(error) => {
                eprintln!("Native preview kept the previous surface: {error}");
                None
            }
        }
    }
}

#[cfg(feature = "native-preview")]
fn parse_pulse(argument: &str) -> io::Result<(&str, necrosis_ui_gpu::PulseValue)> {
    use necrosis_ui_gpu::PulseValue;

    let (path, raw) = argument.split_once('=').ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a native pulse assignment PATH=VALUE",
        )
    })?;
    let value = if let Some(text) = raw.strip_prefix("str:") {
        PulseValue::Text(text.into())
    } else if let Ok(value) = raw.parse::<i64>() {
        PulseValue::Int(value)
    } else if let Ok(value) = raw.parse::<bool>() {
        PulseValue::Bool(value)
    } else {
        PulseValue::Text(raw.into())
    };
    Ok((path, value))
}

#[cfg(feature = "native-preview")]
fn as_io(error: &dyn std::error::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, error.to_string())
}

#[cfg(all(test, feature = "native-preview"))]
mod tests {
    use std::fs;

    use necrosis_ui_gpu::PulseValue;

    use super::Session;

    #[test]
    fn watcher_recovers_from_invalid_edits_and_source_set_changes() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let app = root.join("app.nc");
        fs::write(
            &app,
            r#"surface View(count: pulse[int]) { Text("Before: {count}") }"#,
        )
        .unwrap();
        let mut watcher = Session::new(root, "View", false, Vec::new());
        let mut active = watcher.build(true).unwrap().unwrap();
        active.set_pulse("count", PulseValue::Int(11)).unwrap();
        assert!(watcher.poll().is_none());

        fs::write(&app, "surface View {").unwrap();
        assert!(watcher.poll().is_none());
        assert!(watcher.poll().is_none());
        assert_eq!(active.pulse("count"), Some(&PulseValue::Int(11)));

        let extra = root.join("labels.nc");
        fs::write(
            &extra,
            r#"expose surface Caption(value: pulse[int]) { Text("After repair: {value}") }"#,
        )
        .unwrap();
        fs::write(
            &app,
            "graft labels::Caption; surface View(count: pulse[int]) { Caption(count) }",
        )
        .unwrap();
        let mut repaired = watcher.poll().expect("repaired project should mount");
        assert!(repaired.restore_pulses_from(&active).unwrap().is_empty());
        assert_eq!(repaired.pulse("count"), Some(&PulseValue::Int(11)));

        fs::remove_file(&extra).unwrap();
        assert!(watcher.poll().is_none());
        fs::write(
            &app,
            r#"surface View(count: pulse[bool]) { Text("New type: {count}") }"#,
        )
        .unwrap();
        let mut changed = watcher.poll().expect("new pulse type should mount");
        assert_eq!(changed.restore_pulses_from(&repaired).unwrap(), ["count"]);
        assert_eq!(changed.pulse("count"), Some(&PulseValue::Bool(false)));
    }
}
