use std::fs;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use necrosis_diags::FileId;
use necrosis_resolve::query::Database;

use super::build::root_path;
use super::check::{source_files, Mode};
use super::web;

const POLL: Duration = Duration::from_millis(15);
const IO_TIMEOUT: Duration = Duration::from_millis(150);
const MAX_CONNECTIONS: usize = 32;
const HEADER_LIMIT: usize = 8192;
const SCRIPT: &str = include_str!("watch.js");
const SPECIMEN: &str = "event: specimen\ndata: updated\n\n";
const STYLESHEET_URL: &str = "event: stylesheet-url\ndata: /__necrosis/style\n\n";

pub(super) type Files = Vec<(PathBuf, Option<(SystemTime, u64)>)>;

pub(super) fn snapshot(path: &Path) -> Files {
    let mut files = source_files(path, Mode::Web).unwrap_or_else(|_| vec![path.to_owned()]);
    files.push(root_path(path).join("Necrosis.toml"));
    if path.is_dir() {
        files.push(path.join("Necrosis.lock"));
    }
    files
        .into_iter()
        .map(|path| {
            let stamp = fs::metadata(&path)
                .and_then(|metadata| Ok((metadata.modified()?, metadata.len())))
                .ok();
            (path, stamp)
        })
        .collect()
}

pub(crate) fn serve(
    path: &Path,
    surface: Option<&str>,
    color: bool,
    port: u16,
    open_browser: bool,
) -> io::Result<()> {
    WebSession::prepare(path, surface, color, bind(port)?).run(open_browser, || false)
}

pub(super) fn bind(port: u16) -> io::Result<TcpListener> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("could not bind web preview on 127.0.0.1:{port}: {error}"),
        )
    })?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

pub(super) struct WebSession<'a> {
    path: &'a Path,
    surface: Option<&'a str>,
    color: bool,
    listener: TcpListener,
    database: Database,
    preview: web::Preview,
    files: Files,
    page: String,
    publication: Publication,
}

impl<'a> WebSession<'a> {
    pub(super) fn prepare(
        path: &'a Path,
        surface: Option<&'a str>,
        color: bool,
        listener: TcpListener,
    ) -> Self {
        let mut database = Database::default();
        let mut preview = web::Preview::default();
        let files = snapshot(path);
        let mut page = String::new();
        let publication = recompile(path, surface, color, &mut database, &mut page, &mut preview);
        Self {
            path,
            surface,
            color,
            listener,
            database,
            preview,
            files,
            page,
            publication,
        }
    }

    #[cfg(feature = "native-preview")]
    pub(super) fn has_page(&self) -> bool {
        !self.page.is_empty()
    }

    pub(super) fn run(self, open_browser: bool, stopped: impl Fn() -> bool) -> io::Result<()> {
        let Self {
            path,
            surface,
            color,
            listener,
            mut database,
            mut preview,
            mut files,
            mut page,
            mut publication,
        } = self;
        let mut clients = Vec::new();
        let mut pending = Vec::new();
        let mut heartbeat = Instant::now();
        let url = format!("http://{}", listener.local_addr()?);
        println!("specimen available at {url}");
        io::stdout().flush()?;
        if open_browser {
            launch_browser(&url);
        }

        while !stopped() {
            let current = snapshot(path);
            if files != current {
                // File IDs follow the sorted source list. Reset caches when that
                // list changes so a reused ID cannot carry a different module.
                let same_paths = files
                    .iter()
                    .map(|(path, _)| path)
                    .eq(current.iter().map(|(path, _)| path));
                if !same_paths {
                    database = Database::default();
                }
                let styles = same_paths
                    .then(|| changed_sources(&files, &current))
                    .flatten()
                    .and_then(|changed| preview.styles(&changed, surface, &mut database))
                    .and_then(|next| stylesheet_update(&page, &next).map(|event| (next, event)));
                files = current;
                publication = if let Some((next, event)) = styles {
                    page = next;
                    Publication::Styles(event)
                } else {
                    recompile(path, surface, color, &mut database, &mut page, &mut preview)
                };
                clients.retain_mut(|client: &mut TcpStream| {
                    client.write_all(publication.update().as_bytes()).is_ok()
                });
            }
            if heartbeat.elapsed() >= Duration::from_secs(10) {
                clients.retain_mut(|client| client.write_all(b": keepalive\n\n").is_ok());
                heartbeat = Instant::now();
            }
            let idle = match listener.accept() {
                Ok((client, _)) => {
                    if pending.len() < MAX_CONNECTIONS {
                        if let Ok(request) = PendingRequest::new(client) {
                            pending.push(request);
                        }
                    }
                    false
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => true,
                Err(error) => return Err(error),
            };
            poll_requests(&mut pending, &mut clients, &page, publication.initial());
            if idle {
                thread::sleep(POLL);
            }
        }
        Ok(())
    }
}

struct PendingRequest {
    stream: TcpStream,
    deadline: Instant,
}

impl PendingRequest {
    fn new(stream: TcpStream) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        Ok(Self {
            stream,
            deadline: Instant::now() + IO_TIMEOUT,
        })
    }

    fn request_line<'a>(&mut self, buffer: &'a mut [u8]) -> io::Result<Option<&'a str>> {
        let bytes = match self.stream.peek(buffer) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(None),
            Err(error) => return Err(error),
        };
        let headers = &buffer[..bytes];
        if !headers.windows(4).any(|line| line == b"\r\n\r\n")
            && !headers.windows(2).any(|line| line == b"\n\n")
        {
            return if bytes == buffer.len() {
                Err(io::ErrorKind::InvalidData.into())
            } else {
                Ok(None)
            };
        }
        // No other reader can consume the bytes already peeked from this socket.
        let headers = &mut buffer[..bytes];
        self.stream.read_exact(headers)?;
        let line = headers.split(|byte| *byte == b'\n').next().unwrap_or(&[]);
        std::str::from_utf8(line)
            .map(Some)
            .map_err(io::Error::other)
    }
}

fn poll_requests(
    pending: &mut Vec<PendingRequest>,
    clients: &mut Vec<TcpStream>,
    page: &str,
    notice: &str,
) {
    if pending.is_empty() {
        return;
    }
    let mut buffer = [0; HEADER_LIMIT];
    for mut request in std::mem::take(pending) {
        match request.request_line(&mut buffer) {
            Ok(Some(line)) => {
                clients.retain(|stream| match stream.peek(&mut [0]) {
                    Ok(bytes) => bytes != 0,
                    Err(error) => error.kind() == io::ErrorKind::WouldBlock,
                });
                if let Ok(Some(stream)) = handle(
                    request.stream,
                    line,
                    page,
                    notice,
                    clients.len() < MAX_CONNECTIONS,
                ) {
                    clients.push(stream);
                }
            }
            Ok(None) if Instant::now() < request.deadline => pending.push(request),
            _ => {}
        }
    }
}

fn changed_sources<'a>(old: &Files, current: &'a Files) -> Option<Vec<(FileId, &'a Path)>> {
    let mut changes = Vec::new();
    for (index, (before, (path, stamp))) in old.iter().zip(current).enumerate() {
        if before.1 != *stamp {
            // The manifest may change the render options and is watched last.
            if index + 1 == current.len() {
                return None;
            }
            changes.push((FileId(u32::try_from(index).ok()?), path.as_path()));
        }
    }
    Some(changes)
}

enum Publication {
    Page,
    Styles(String),
    Lesion,
}

impl Publication {
    fn initial(&self) -> &str {
        match self {
            Self::Lesion => {
                "event: lesion\ndata: Build failed. See the terminal for the pathology report.\n\n"
            }
            _ => SPECIMEN,
        }
    }

    fn update(&self) -> &str {
        match self {
            Self::Styles(event) => event,
            _ => self.initial(),
        }
    }
}

fn stylesheet(html: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = html.split_once("    <style>\n")?;
    let (css, after) = rest.split_once("    </style>\n")?;
    Some((before, css, after))
}

fn stylesheet_update(previous: &str, next: &str) -> Option<String> {
    let (previous_head, _, previous_body) = stylesheet(previous)?;
    let (head, css, body) = stylesheet(next)?;
    if previous_head != head || previous_body != body {
        return None;
    }
    // Keep large edits off the nonblocking SSE socket. The client can
    // download the stylesheet without fetching and parsing a whole page.
    if css.len() > 32 * 1024 {
        return Some(STYLESHEET_URL.to_owned());
    }
    let mut event = String::from("event: stylesheet\n");
    for line in css.split('\n') {
        event.push_str("data: ");
        event.push_str(line);
        event.push('\n');
    }
    event.push('\n');
    Some(event)
}

fn launch_browser(url: &str) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    match Command::new(opener)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(mut child) => {
            thread::spawn(move || match child.wait() {
                Ok(status) if status.success() => {}
                _ => eprintln!("note: browser launcher failed. Open the printed specimen URL."),
            });
        }
        Err(error) => {
            eprintln!(
                "note: browser launcher unavailable ({error}). Open the printed specimen URL."
            );
        }
    }
}

fn recompile(
    path: &Path,
    surface: Option<&str>,
    color: bool,
    database: &mut Database,
    page: &mut String,
    preview: &mut web::Preview,
) -> Publication {
    match preview.build(path, surface, color, database) {
        Ok(Some(next)) => {
            let publication =
                stylesheet_update(page, &next).map_or(Publication::Page, Publication::Styles);
            *page = next;
            publication
        }
        Ok(None) => Publication::Lesion,
        Err(error) => {
            eprintln!("ERROR [lesion: E901]\n  {error}");
            Publication::Lesion
        }
    }
}

fn handle(
    mut stream: TcpStream,
    request: &str,
    page: &str,
    notice: &str,
    can_subscribe: bool,
) -> io::Result<Option<TcpStream>> {
    // Headers are complete. Only the response write can now block.
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let mut request = request.split_ascii_whitespace();
    let route = match (request.next(), request.next()) {
        (Some("GET"), Some(path)) => path,
        _ => "",
    };
    match route {
        "/" => {
            let content = if page.is_empty() {
                "<!doctype html><meta charset=utf-8><main>Waiting for a successful build.</main>"
            } else {
                page
            };
            let inline = format!(
                "    <script type=\"module\">\n{}    </script>\n",
                necrosis_web::ISLAND_BOOT
            );
            let shell = content.replacen(&inline, "", 1);
            let tools = "<output role=\"status\" id=\"necrosis-status\"></output><script type=\"module\" src=\"/__necrosis/watch.js\"></script>";
            let content = if let Some((body, closing)) = shell.rsplit_once("</body>") {
                format!("{body}{tools}</body>{closing}")
            } else {
                format!("{shell}{tools}")
            };
            response(&mut stream, "200 OK", "text/html; charset=utf-8", &content)?;
        }
        "/__necrosis/page" => response(&mut stream, "200 OK", "text/html; charset=utf-8", page)?,
        "/__necrosis/style" => response(
            &mut stream,
            "200 OK",
            "text/css; charset=utf-8",
            stylesheet(page).map_or("", |(_, css, _)| css),
        )?,
        "/__necrosis/islands.js" => response(
            &mut stream,
            "200 OK",
            "text/javascript; charset=utf-8",
            necrosis_web::ISLAND_BOOT,
        )?,
        "/__necrosis/watch.js" => response(
            &mut stream,
            "200 OK",
            "text/javascript; charset=utf-8",
            SCRIPT,
        )?,
        "/__necrosis/events" if can_subscribe => {
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\r\n{notice}"
            )?;
            stream.set_nonblocking(true)?;
            return Ok(Some(stream));
        }
        "/__necrosis/events" => response(&mut stream, "503 Service Unavailable", "text/plain", "")?,
        _ => response(&mut stream, "404 Not Found", "text/plain", "")?,
    }
    Ok(None)
}

fn response(stream: &mut TcpStream, status: &str, mime: &str, content: &str) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        content.len()
    )?;
    stream.write_all(content.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::{stylesheet_update, STYLESHEET_URL};

    #[test]
    fn preview_server_releases_its_listener_when_stopped() {
        use std::{
            fs,
            io::{Read, Write},
            net::TcpStream,
            sync::atomic::{AtomicBool, Ordering},
            thread,
            time::Duration,
        };

        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("app.nc");
        fs::write(&source, r#"surface Page { Text("Preview lifecycle") }"#).unwrap();
        let stop = AtomicBool::new(false);
        let listener = super::bind(0).unwrap();
        let address = listener.local_addr().unwrap();
        let page = thread::scope(|scope| {
            let worker = scope.spawn(|| {
                super::WebSession::prepare(&source, Some("Page"), false, listener)
                    .run(false, || stop.load(Ordering::Acquire))
            });
            let page = (|| -> std::io::Result<String> {
                let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
                stream.set_read_timeout(Some(Duration::from_secs(2)))?;
                stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")?;
                let mut page = String::new();
                stream.read_to_string(&mut page)?;
                Ok(page)
            })();
            stop.store(true, Ordering::Release);
            worker.join().unwrap().unwrap();
            page.unwrap()
        });
        assert!(page.contains("Preview lifecycle"));
        assert!(TcpStream::connect_timeout(&address, Duration::from_secs(1)).is_err());
    }

    #[test]
    fn preview_reads_headers_that_arrive_after_accept() {
        use std::io::{Read, Write};
        use std::net::{Ipv4Addr, TcpListener, TcpStream};
        use std::thread;

        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (stream, _) = listener.accept().unwrap();
        let mut pending = vec![super::PendingRequest::new(stream).unwrap()];
        let mut clients = Vec::new();
        client
            .write_all(b"GET /__necrosis/page HTTP/1.1\r\n")
            .unwrap();
        super::poll_requests(&mut pending, &mut clients, "Preview", "");
        assert_eq!(pending.len(), 1);
        client.write_all(b"Host: localhost\r\n\r\n").unwrap();
        while let Some(request) = pending.first() {
            assert!(std::time::Instant::now() < request.deadline);
            super::poll_requests(&mut pending, &mut clients, "Preview", "");
            thread::sleep(super::POLL);
        }
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(response.ends_with("\r\n\r\nPreview"));
    }

    #[test]
    fn large_stylesheets_use_a_dedicated_download() {
        let old = "<head>    <style>\n.old {}\n    </style>\n</head><main></main>";
        let new = old.replace(".old {}", &"/*rule*/\n".repeat(4096));
        assert_eq!(
            stylesheet_update(old, &new).as_deref(),
            Some(STYLESHEET_URL)
        );
    }
}
