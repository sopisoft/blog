use serde_json::{Value, json};

use crate::store::Media;

pub fn file(media: &Media) -> Value {
    json!({
        "id": media.id,
        "name": media.name,
        "mime": media.mime,
        "path": media.virtual_path(),
        "suggestedPath": media.suggested_path(),
    })
}

pub fn files(media: &[Media]) -> Vec<Value> {
    media.iter().map(file).collect()
}
