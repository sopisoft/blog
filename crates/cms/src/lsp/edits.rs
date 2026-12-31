use serde_json::Value;

pub(super) const PREAMBLE_LINES: i64 = 3;

fn strip_formatted_preamble(text: &str) -> Option<&str> {
    let import_idx = text.find("#import \"/builtin.typ\":")?;
    let after_import = &text[import_idx..];
    let last_idx = after_import.find("post")?;
    let rest = &after_import[last_idx + "post".len()..];
    let newline_idx = rest.find('\n')?;
    Some(&rest[newline_idx + 1..])
}

pub(super) fn adjust_main_formatting(result: &mut Value) {
    let Some(edits) = result.as_array_mut() else {
        return;
    };
    let mut adjusted = Vec::with_capacity(edits.len());
    for mut edit in edits.drain(..) {
        let start_line = edit
            .pointer("/range/start/line")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let end_line = edit
            .pointer("/range/end/line")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        if end_line < PREAMBLE_LINES {
            continue;
        }
        if start_line < PREAMBLE_LINES {
            if let Some(new_text) = edit.get("newText").and_then(Value::as_str)
                && let Some(stripped) = strip_formatted_preamble(new_text)
            {
                edit["newText"] = Value::String(stripped.to_owned());
                if let Some(start) = edit.pointer_mut("/range/start") {
                    *start = serde_json::json!({ "line": 0, "character": 0 });
                }
                if let Some(end) = edit.pointer_mut("/range/end") {
                    shift_position(end, -PREAMBLE_LINES);
                }
                adjusted.push(edit);
            }
            continue;
        }
        shift_ranges(&mut edit, -PREAMBLE_LINES);
        adjusted.push(edit);
    }
    *edits = adjusted;
}

pub(super) fn rewrite_uris(value: &mut Value, from: &str, to: &str) {
    match value {
        Value::String(s) => {
            if s == from || s.starts_with(&format!("{from}/")) {
                *s = s.replacen(from, to, 1);
            }
        }
        Value::Array(items) => {
            for item in items {
                rewrite_uris(item, from, to);
            }
        }
        Value::Object(map) => {
            for v in map.values_mut() {
                rewrite_uris(v, from, to);
            }
        }
        _ => {}
    }
}

pub(super) fn shift_position(value: &mut Value, delta: i64) {
    if let Some(obj) = value.as_object_mut()
        && let Some(line) = obj.get("line").and_then(Value::as_i64)
        && obj.contains_key("character")
    {
        obj.insert("line".into(), Value::from((line + delta).max(0)));
    }
}

pub(super) fn shift_ranges(value: &mut Value, delta: i64) {
    match value {
        Value::Array(items) => {
            for item in items {
                shift_ranges(item, delta);
            }
        }
        Value::Object(map) => {
            if map.contains_key("start") && map.contains_key("end") && map.len() == 2 {
                if let Some(start) = map.get_mut("start") {
                    shift_position(start, delta);
                }
                if let Some(end) = map.get_mut("end") {
                    shift_position(end, delta);
                }
                return;
            }
            for v in map.values_mut() {
                shift_ranges(v, delta);
            }
        }
        _ => {}
    }
}
