//! Language Server Protocol over standard input and output.
#![deny(unsafe_code)]

mod document;
mod transport;

use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};

use document::{index_lines, indexed_range, location_range, Document};
use necrosis_diags::{FileId, Lesion, Span};
use serde_json::{json, Value};

#[derive(PartialEq, Eq)]
enum State {
    Starting,
    Running,
    Stopped,
}

/// An open editor buffer, including any unsaved edits.
pub struct Buffer<'a> {
    pub uri: &'a str,
    pub text: &'a str,
}

/// Checker results for one open buffer.
pub struct Diagnostics {
    pub uri: String,
    pub file: FileId,
    pub lesions: Vec<Lesion>,
}

/// A source location and the text used to compute its editor coordinates.
pub struct Location<'a> {
    pub uri: String,
    pub text: &'a str,
    pub span: Span,
}

/// Text and source range for the name under an editor cursor.
pub struct Hover<'a> {
    pub text: &'a str,
    pub span: Span,
    pub contents: String,
}

/// Compiler operations requested by the protocol server.
pub trait Analysis {
    fn refresh(&mut self, uri: &str, buffers: &[Buffer<'_>]) -> Vec<Diagnostics>;
    fn definition(&mut self, uri: &str, offset: u32) -> Option<Location<'_>>;
    fn hover(&mut self, uri: &str, offset: u32) -> Option<Hover<'_>>;
    fn references(
        &mut self,
        uri: &str,
        offset: u32,
        include_declaration: bool,
    ) -> Vec<Location<'_>>;
}

/// Serve editor requests. After an edit, the checker receives the URI that
/// changed and a snapshot of all remaining open buffers.
///
/// Returns true after an orderly shutdown.
/// # Errors
/// Returns I/O and framing errors.
pub fn serve(
    mut input: impl BufRead,
    mut output: impl Write,
    analysis: impl Analysis,
) -> io::Result<bool> {
    let mut server = Server {
        state: State::Starting,
        documents: BTreeMap::new(),
        analysis,
    };
    while let Some(bytes) = transport::read(&mut input)? {
        let Ok(message) = serde_json::from_slice::<Value>(&bytes) else {
            transport::write(&mut output, &error(&Value::Null, -32700, "Parse error"))?;
            continue;
        };
        if message["jsonrpc"] == "2.0" && message["method"] == "exit" && message.get("id").is_none()
        {
            return Ok(server.state == State::Stopped);
        }
        for reply in server.handle(&message) {
            transport::write(&mut output, &reply)?;
        }
    }
    Ok(server.state == State::Stopped)
}

struct Server<F> {
    state: State,
    documents: BTreeMap<String, Document>,
    analysis: F,
}

impl<F: Analysis> Server<F> {
    fn handle(&mut self, message: &Value) -> Vec<Value> {
        let id = message.get("id");
        let (Some("2.0"), Some(method)) = (message["jsonrpc"].as_str(), message["method"].as_str())
        else {
            return vec![error(id.unwrap_or(&Value::Null), -32600, "Invalid request")];
        };
        let params = &message["params"];
        if let Some(id) = id {
            return vec![self.request(id, method, params)];
        }
        if self.state != State::Running {
            return Vec::new();
        }
        let Some(uri) = self.update(method, params) else {
            return Vec::new();
        };
        let buffers: Vec<_> = self
            .documents
            .iter()
            .map(|(uri, doc)| Buffer {
                uri,
                text: &doc.text,
            })
            .collect();
        let mut replies = Vec::new();
        if method == "textDocument/didClose" {
            replies.push(publish(&json!({"uri":uri,"diagnostics":[]})));
        }
        replies.extend(
            self.analysis
                .refresh(uri, &buffers)
                .into_iter()
                .filter_map(|report| {
                    let doc = self.documents.get(&report.uri)?;
                    Some(publish(&json!({
                        "uri":report.uri,"version":doc.version,
                        "diagnostics":doc.diagnostics(report.file, report.lesions, &report.uri)
                    })))
                }),
        );
        replies
    }

    fn request(&mut self, id: &Value, method: &str, params: &Value) -> Value {
        let result = match (&self.state, method) {
            (State::Starting, "initialize") => {
                self.state = State::Running;
                json!({
                    "serverInfo":{"name":"Necrosis"},
                    "capabilities":{
                        "positionEncoding":"utf-16",
                        "textDocumentSync":{"openClose":true,"change":1,"save":true},
                        "documentSymbolProvider":true,
                        "definitionProvider":true,
                        "hoverProvider":true,
                        "referencesProvider":true,
                        "documentFormattingProvider":true
                    }
                })
            }
            (State::Starting, _) => return error(id, -32002, "Server not initialized"),
            (State::Stopped, _) | (_, "initialize") => return error(id, -32600, "Invalid request"),
            (State::Running, "shutdown") => {
                self.state = State::Stopped;
                Value::Null
            }
            (State::Running, "textDocument/documentSymbol" | "textDocument/formatting") => {
                let Some(uri) = params["textDocument"]["uri"].as_str() else {
                    return error(id, -32602, "Missing document URI");
                };
                match self.documents.get_mut(uri) {
                    Some(doc) if method == "textDocument/documentSymbol" => json!(doc.symbols()),
                    Some(doc) => json!(doc.format()),
                    None => json!([]),
                }
            }
            (
                State::Running,
                "textDocument/definition" | "textDocument/hover" | "textDocument/references",
            ) => {
                let position = &params["position"];
                let (Some(uri), Some(line), Some(character)) = (
                    params["textDocument"]["uri"].as_str(),
                    index(&position["line"]),
                    index(&position["character"]),
                ) else {
                    return error(id, -32602, "Missing document URI or position");
                };
                let offset = self
                    .documents
                    .get(uri)
                    .and_then(|doc| doc.offset(line, character));
                offset.map_or(Value::Null, |offset| {
                    if method == "textDocument/references" {
                        let include_declaration = params["context"]["includeDeclaration"]
                            .as_bool()
                            .unwrap_or(false);
                        let references = self.analysis.references(uri, offset, include_declaration);
                        locations_json(references)
                    } else {
                        self.position_query(method, uri, offset)
                    }
                })
            }
            _ => return error(id, -32601, "Method not found"),
        };
        json!({"jsonrpc":"2.0","id":id,"result":result})
    }

    fn position_query(&mut self, method: &str, uri: &str, offset: u32) -> Value {
        let result = if method == "textDocument/hover" {
            self.analysis.hover(uri, offset).and_then(|hover| {
                let range = location_range(hover.text, hover.span)?;
                Some(json!({
                    "range":range,"contents":{"kind":"plaintext","value":hover.contents}
                }))
            })
        } else {
            self.analysis
                .definition(uri, offset)
                .as_ref()
                .and_then(location_json)
        };
        result.unwrap_or(Value::Null)
    }

    fn update<'a>(&mut self, method: &str, params: &'a Value) -> Option<&'a str> {
        let info = &params["textDocument"];
        let uri = info["uri"].as_str()?;
        match method {
            "textDocument/didOpen" => {
                let doc = Document::new(info["version"].as_i64()?, info["text"].as_str()?);
                self.documents.insert(uri.to_owned(), doc);
            }
            "textDocument/didChange" => {
                let doc = self.documents.get_mut(uri)?;
                let version = info["version"].as_i64()?;
                let changes = params["contentChanges"].as_array()?;
                if version <= doc.version
                    || changes.iter().any(|change| change.get("range").is_some())
                {
                    return None;
                }
                doc.replace(version, changes.last()?["text"].as_str()?);
            }
            "textDocument/didSave" => {
                self.documents.get(uri)?;
            }
            "textDocument/didClose" => {
                self.documents.remove(uri)?;
            }
            _ => return None,
        }
        Some(uri)
    }
}

fn locations_json(references: Vec<Location<'_>>) -> Value {
    let mut results = Vec::with_capacity(references.len());
    let mut lines = Vec::new();
    let mut file = None;
    for location in references {
        if file != Some(location.span.file) {
            index_lines(location.text, &mut lines);
            file = Some(location.span.file);
        }
        if let Some(range) = indexed_range(location.text, &lines, location.span) {
            results.push(json!({"uri": location.uri, "range": range}));
        }
    }
    Value::Array(results)
}

fn location_json(location: &Location<'_>) -> Option<Value> {
    let range = location_range(location.text, location.span)?;
    Some(json!({"uri":location.uri,"range":range}))
}

fn index(value: &Value) -> Option<usize> {
    usize::try_from(value.as_u64()?).ok()
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn publish(params: &Value) -> Value {
    json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":params})
}
