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

/// An editor completion with an explicit replacement range.
pub struct Completion {
    pub span: Span,
    pub label: String,
    pub replacement: String,
    pub kind: u32,
    pub detail: String,
}

/// Proposed replacements in a single editor document.
pub struct RenameFile {
    pub uri: String,
    pub text: String,
    pub spans: Vec<Span>,
}

/// A diagnostic fix backed by edits to the current workspace snapshot.
pub struct QuickFix {
    pub title: String,
    pub files: Vec<RenameFile>,
    pub replacement: String,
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
    fn complete(&mut self, uri: &str, offset: u32) -> Vec<Completion>;
    fn quick_fixes(
        &mut self,
        uri: &str,
        start: u32,
        end: u32,
        buffers: &[Buffer<'_>],
    ) -> Vec<QuickFix>;
    fn prepare_rename(&mut self, uri: &str, offset: u32) -> Option<Span>;
    /// Calculate and validate rename edits against the current open buffers.
    /// # Errors
    /// Explains why a complete rename cannot be calculated.
    fn rename(
        &mut self,
        uri: &str,
        offset: u32,
        name: &str,
        buffers: &[Buffer<'_>],
    ) -> Result<Vec<RenameFile>, String>;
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
        versioned_edits: false,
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
    versioned_edits: bool,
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
        let buffers = open_buffers(&self.documents);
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
                self.versioned_edits = params["capabilities"]["workspace"]["workspaceEdit"]
                    ["documentChanges"]
                    .as_bool()
                    .unwrap_or(false);
                json!({
                    "serverInfo":{"name":"Necrosis"},
                    "capabilities":{
                        "positionEncoding":"utf-16",
                        "textDocumentSync":{"openClose":true,"change":1,"save":true},
                        "documentSymbolProvider":true,
                        "definitionProvider":true,
                        "hoverProvider":true,
                        "referencesProvider":true,
                        "codeActionProvider":{"codeActionKinds":["quickfix"]},
                        "completionProvider":{"triggerCharacters":["."]},
                        "renameProvider":{"prepareProvider":true},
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
            (State::Running, "textDocument/codeAction") => self.code_actions(params),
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
                "textDocument/definition"
                | "textDocument/hover"
                | "textDocument/references"
                | "textDocument/completion"
                | "textDocument/prepareRename"
                | "textDocument/rename",
            ) => {
                let position = &params["position"];
                let (Some(uri), Some(line), Some(character)) = (
                    params["textDocument"]["uri"].as_str(),
                    index(&position["line"]),
                    index(&position["character"]),
                ) else {
                    return error(id, -32602, "Missing document URI or position");
                };
                let document = self.documents.get(uri);
                let offset = document.and_then(|doc| doc.offset(line, character));
                if let Some(offset) = offset {
                    match method {
                        "textDocument/references" => {
                            let include_declaration = params["context"]["includeDeclaration"]
                                .as_bool()
                                .unwrap_or(false);
                            locations_json(self.analysis.references(
                                uri,
                                offset,
                                include_declaration,
                            ))
                        }
                        "textDocument/prepareRename" => self
                            .analysis
                            .prepare_rename(uri, offset)
                            .and_then(|span| location_range(&document?.text, span))
                            .unwrap_or(Value::Null),
                        "textDocument/rename" => match self.rename_query(uri, offset, params) {
                            Ok(changes) => changes,
                            Err((code, message)) => return error(id, code, &message),
                        },
                        _ => self.position_query(method, uri, offset),
                    }
                } else {
                    Value::Null
                }
            }
            _ => return error(id, -32601, "Method not found"),
        };
        json!({"jsonrpc":"2.0","id":id,"result":result})
    }

    fn code_actions(&mut self, params: &Value) -> Value {
        if params["context"]["only"]
            .as_array()
            .is_some_and(|kinds| !kinds.iter().any(|kind| kind == "quickfix" || kind == ""))
        {
            return json!([]);
        }
        let Some(uri) = params["textDocument"]["uri"].as_str() else {
            return json!([]);
        };
        let bounds = || {
            let document = self.documents.get(uri)?;
            let offset = |key: &str| {
                let item = &params["range"][key];
                document.offset(index(&item["line"])?, index(&item["character"])?)
            };
            Some((offset("start")?, offset("end")?))
        };
        let Some((start, end)) = bounds().filter(|(start, end)| start <= end) else {
            return json!([]);
        };
        let fixes: Vec<_> = self
            .analysis
            .quick_fixes(uri, start, end, &open_buffers(&self.documents))
            .into_iter()
            .filter_map(|fix| {
                let edit = rename_json(
                    fix.files,
                    &fix.replacement,
                    &self.documents,
                    self.versioned_edits,
                )?;
                Some(json!({"title":fix.title,"kind":"quickfix","edit":edit}))
            })
            .collect();
        json!(fixes)
    }

    fn rename_query(
        &mut self,
        uri: &str,
        offset: u32,
        params: &Value,
    ) -> Result<Value, (i32, String)> {
        let name = params["newName"]
            .as_str()
            .ok_or_else(|| (-32602, "Missing new name".into()))?;
        let files = self
            .analysis
            .rename(uri, offset, name, &open_buffers(&self.documents))
            .map_err(|message| (-32803, message))?;
        rename_json(files, name, &self.documents, self.versioned_edits)
            .ok_or_else(|| (-32803, "An edit range no longer maps to the source".into()))
    }

    fn position_query(&mut self, method: &str, uri: &str, offset: u32) -> Value {
        if method == "textDocument/completion" {
            let items = self.analysis.complete(uri, offset);
            let Some(doc) = self.documents.get(uri) else {
                return Value::Null;
            };
            let items: Vec<_> = items
                .into_iter()
                .filter_map(|item| {
                    let range = location_range(&doc.text, item.span)?;
                    Some(json!({
                        "label":item.label,"kind":item.kind,"detail":item.detail,
                        "textEdit":{"range":range,"newText":item.replacement}
                    }))
                })
                .collect();
            return json!(items);
        }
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

fn open_buffers(documents: &BTreeMap<String, Document>) -> Vec<Buffer<'_>> {
    documents
        .iter()
        .map(|(uri, doc)| Buffer {
            uri,
            text: &doc.text,
        })
        .collect()
}

fn rename_json(
    files: Vec<RenameFile>,
    name: &str,
    documents: &BTreeMap<String, Document>,
    versioned: bool,
) -> Option<Value> {
    let mut changes = serde_json::Map::new();
    let mut document_changes = Vec::new();
    let mut lines = Vec::new();
    for file in files {
        index_lines(&file.text, &mut lines);
        let edits: Vec<_> = file
            .spans
            .into_iter()
            .map(|span| {
                indexed_range(&file.text, &lines, span)
                    .map(|range| json!({"range":range,"newText":name}))
            })
            .collect::<Option<_>>()?;
        if versioned {
            let version = documents.get(&file.uri).map(|doc| doc.version);
            document_changes.push(json!({
                "textDocument":{"uri":file.uri,"version":version},"edits":edits
            }));
        } else {
            changes.insert(file.uri, json!(edits));
        }
    }
    if versioned {
        Some(json!({"documentChanges":document_changes}))
    } else {
        Some(json!({"changes":changes}))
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
