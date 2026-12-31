use axum::http::StatusCode;

use crate::{WebError, bad, store::Media};

pub fn conflict(message: &str) -> WebError {
    WebError(StatusCode::CONFLICT, message.into())
}

pub fn valid_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 512
        && !matches!(
            path.split('/').next(),
            Some("main.typ" | crate::render::BUILTIN_PATH)
        )
        && path.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part.trim() == part
                && part.len() <= 255
                && !part.chars().any(|c| {
                    c.is_control() || matches!(c, '\\' | ':' | '"' | '<' | '>' | '|' | '?' | '*')
                })
        })
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn validated_path(candidate: &str, assigned: &[Media], skip: &str) -> Result<String, WebError> {
    let path = candidate.trim();
    if !valid_path(path) {
        return Err(bad(
            "仮想パスは assets/photo.png のように指定してください。",
        ));
    }
    if assigned.iter().filter(|item| item.id != skip).any(|item| {
        let other = item.virtual_path();
        other == path
            || other
                .strip_prefix(path)
                .is_some_and(|suffix| suffix.starts_with('/'))
            || path
                .strip_prefix(&other)
                .is_some_and(|suffix| suffix.starts_with('/'))
    }) {
        return Err(conflict("この仮想パスは既に使われています。"));
    }
    Ok(path.to_owned())
}

pub fn content_type(bytes: &[u8]) -> &'static str {
    match infer::get(bytes).map(|kind| kind.mime_type()) {
        Some(mime @ ("image/png" | "image/jpeg" | "image/gif" | "image/webp")) => mime,
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_project_relative_and_cannot_replace_a_folder() {
        let assigned = [Media {
            id: "a".repeat(32),
            name: "photo.png".into(),
            mime: "image/png".into(),
            path: Some("figures/photo.png".into()),
        }];
        assert!(valid_path("figures/画像.png"));
        for path in [
            "/absolute",
            "figures/../private",
            "figures//photo.png",
            "main.typ/folder",
            "builtin.typ",
            "builtin.typ/folder",
            "figures\\photo.png",
        ] {
            assert!(!valid_path(path), "{path}");
        }
        for path in ["figures", "figures/photo.png", "figures/photo.png/extra"] {
            assert!(validated_path(path, &assigned, "").is_err(), "{path}");
        }
        assert!(validated_path("figures/another.png", &assigned, "").is_ok());
    }
}
