//! Language Server Protocol over standard input and output.
#![deny(unsafe_code)]

mod document;
mod transport;

use std::collections::HashMap;
use std::io::{self, BufRead, Write};

use document::{Document, FILE};
use necrosis_diags::{FileId, Lesion};
use necrosis_resolve::query::Database;
use serde_json::{json, Value};

#[derive(PartialEq, Eq)]
enum State {
    Starting,
    Running,
    Stopped,
}

/// Serve editor requests. The checker receives a database whose document
/// source already contains the current buffer, including unsaved edits.
///
/// Returns true after an orderly shutdown.
/// # Errors
/// Returns I/O and framing errors.
pub fn serve(
    mut input: impl BufRead,
    mut output: impl Write,
    check: impl FnMut(&mut Database, FileId, &str) -> Vec<Lesion>,
) -> io::Result<bool> {
    let mut server = Server {
        state: State::Starting,
        documents: HashMap::new(),
        check,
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
        if let Some(reply) = server.handle(&message) {
            transport::write(&mut output, &reply)?;
        }
    }
    Ok(server.state == State::Stopped)
}

struct Server<F> {
    state: State,
    documents: HashMap<String, Document>,
    check: F,
}

impl<F: FnMut(&mut Database, FileId, &str) -> Vec<Lesion>> Server<F> {
    fn handle(&mut self, message: &Value) -> Option<Value> {
        let id = message.get("id");
        let (Some("2.0"), Some(method)) = (message["jsonrpc"].as_str(), message["method"].as_str())
        else {
            return Some(error(id.unwrap_or(&Value::Null), -32600, "Invalid request"));
        };
        let params = &message["params"];
        if let Some(id) = id {
            Some(self.request(id, method, params))
        } else if self.state == State::Running {
            self.notify(method, params)
        } else {
            None
        }
    }

    fn request(&mut self, id: &Value, method: &str, params: &Value) -> Value {
        let result = match (&self.state, method) {
            (State::Starting, "initialize") => {
                self.state = State::Running;
                json!({
                    "serverInfo":{"name":"Necrosis"},
                    "capabilities":{
                        "positionEncoding":"utf-16",
                        "textDocumentSync":{"openClose":true,"change":1},
                        "documentSymbolProvider":true,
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
            _ => return error(id, -32601, "Method not found"),
        };
        json!({"jsonrpc":"2.0","id":id,"result":result})
    }

    fn notify(&mut self, method: &str, params: &Value) -> Option<Value> {
        let info = &params["textDocument"];
        let uri = info["uri"].as_str()?;
        let doc = match method {
            "textDocument/didOpen" => {
                let doc = Document::new(info["version"].as_i64()?, info["text"].as_str()?);
                self.documents.insert(uri.to_owned(), doc);
                self.documents.get_mut(uri)?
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
                doc
            }
            "textDocument/didClose" => {
                self.documents.remove(uri)?;
                return Some(publish(&json!({"uri":uri,"diagnostics":[]})));
            }
            _ => return None,
        };
        let lesions = (self.check)(&mut doc.db, FILE, uri);
        Some(publish(&json!({
            "uri":uri,"version":doc.version,"diagnostics":doc.diagnostics(lesions, uri)
        })))
    }
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn publish(params: &Value) -> Value {
    json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":params})
}
