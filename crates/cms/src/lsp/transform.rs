use std::collections::HashMap;

use serde_json::Value;

use crate::render::BUILTIN_IMPORT;

use super::edits::{
    PREAMBLE_LINES, adjust_main_formatting, rewrite_uris, shift_position, shift_ranges,
};

const VIRTUAL_ROOT_URI: &str = "file:///workspace";
const MAIN_DOC_URI: &str = "file:///workspace/main.typ";
pub const PREAMBLE: &str = "#let blog-image(id, alt: \"\") = []\n#let blog-file(path, label: none) = if label == none { [#path] } else { [#label] }\n";

#[derive(Default)]
pub struct Tracker {
    pending: HashMap<String, RequestKind>,
}

#[derive(Clone, Copy)]
struct RequestKind {
    main_doc: bool,
    formatting: bool,
}

impl Tracker {
    pub fn client_message(&mut self, value: &mut Value, real_root: &str) {
        let main_doc = is_main_doc(value, real_root);
        let method = value
            .get("method")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(id) = value.get("id").map(id_key)
            && let Some(ref method) = method
        {
            self.pending.insert(
                id,
                RequestKind {
                    main_doc,
                    formatting: method == "textDocument/formatting",
                },
            );
        }
        rewrite_uris(value, VIRTUAL_ROOT_URI, real_root);
        if !main_doc {
            return;
        }
        let Some(method) = method else {
            return;
        };
        let Some(params) = value.get_mut("params") else {
            return;
        };
        match method.as_str() {
            "textDocument/didOpen" => {
                if let Some(slot) = params.pointer_mut("/textDocument/text")
                    && let Some(text) = slot.as_str()
                {
                    *slot = Value::String(format!("{PREAMBLE}{BUILTIN_IMPORT}{text}"));
                }
            }
            "textDocument/didChange" => {
                if let Some(changes) = params
                    .get_mut("contentChanges")
                    .and_then(Value::as_array_mut)
                {
                    for change in changes {
                        if change.get("range").is_none() {
                            if let Some(text) = change.get("text").and_then(Value::as_str) {
                                let updated = format!("{PREAMBLE}{BUILTIN_IMPORT}{text}");
                                change["text"] = Value::String(updated);
                            }
                        } else {
                            shift_ranges(change, PREAMBLE_LINES);
                        }
                    }
                }
            }
            _ => {
                if let Some(position) = params.get_mut("position") {
                    shift_position(position, PREAMBLE_LINES);
                }
                shift_ranges(params, PREAMBLE_LINES);
            }
        }
    }

    pub fn server_message(&mut self, value: &mut Value, real_root: &str) {
        rewrite_uris(value, real_root, VIRTUAL_ROOT_URI);
        if value.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics") {
            if !is_main_doc(value, real_root) {
                return;
            }
            if let Some(diagnostics) = value
                .pointer_mut("/params/diagnostics")
                .and_then(Value::as_array_mut)
            {
                diagnostics.retain(|diag| {
                    diag.pointer("/range/start/line")
                        .and_then(Value::as_i64)
                        .is_none_or(|line| line >= PREAMBLE_LINES)
                });
                for diag in diagnostics {
                    shift_ranges(diag, -PREAMBLE_LINES);
                }
            }
            return;
        }
        let kind = value
            .get("id")
            .map(id_key)
            .and_then(|id| self.pending.remove(&id));
        let Some(kind) = kind else {
            return;
        };
        if !kind.main_doc {
            return;
        }
        if let Some(result) = value.get_mut("result") {
            if kind.formatting {
                adjust_main_formatting(result);
            } else {
                shift_ranges(result, -PREAMBLE_LINES);
            }
        }
    }
}

fn id_key(id: &Value) -> String {
    id.to_string()
}

fn is_main_doc(value: &Value, real_root: &str) -> bool {
    let real_main = format!("{real_root}/main.typ");
    let uri = value
        .pointer("/params/textDocument/uri")
        .or_else(|| value.pointer("/params/uri"))
        .and_then(Value::as_str);
    matches!(uri, Some(u) if u == MAIN_DOC_URI || u == real_main)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn strips_preamble_from_main_doc_formatting_response() {
        let mut tracker = Tracker::default();
        let real_root = "file:///tmp/ws";
        let mut req = json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "textDocument/formatting",
            "params": { "textDocument": { "uri": MAIN_DOC_URI } }
        });
        tracker.client_message(&mut req, real_root);

        let mut resp = json!({
            "jsonrpc": "2.0",
            "id": 7,
            "result": [{
                "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 5, "character": 0 } },
                "newText": format!("{PREAMBLE}{BUILTIN_IMPORT}= Heading\n\n#let x = 1 + 2\n")
            }]
        });
        tracker.server_message(&mut resp, real_root);
        let edits = resp["result"].as_array().unwrap();
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0]["range"]["start"]["line"], 0);
        assert_eq!(edits[0]["range"]["end"]["line"], 2);
        assert_eq!(edits[0]["newText"], "= Heading\n\n#let x = 1 + 2\n");
    }

    #[test]
    fn does_not_shift_secondary_file_formatting_response() {
        let mut tracker = Tracker::default();
        let real_root = "file:///tmp/ws";
        let mut req = json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "textDocument/formatting",
            "params": { "textDocument": { "uri": "file:///workspace/lib.typ" } }
        });
        tracker.client_message(&mut req, real_root);

        let mut resp = json!({
            "jsonrpc": "2.0",
            "id": 8,
            "result": [{
                "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 1, "character": 5 } },
                "newText": "#let a = 1\n"
            }]
        });
        tracker.server_message(&mut resp, real_root);
        let edits = resp["result"].as_array().unwrap();
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0]["range"]["end"]["line"], 1);
        assert_eq!(edits[0]["newText"], "#let a = 1\n");
    }
}
