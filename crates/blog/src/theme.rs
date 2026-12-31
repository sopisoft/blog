use axum::http::{HeaderMap, header};

pub const COOKIE_NAME: &str = "theme";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn from_headers(headers: &HeaderMap) -> Self {
        let Some(raw) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) else {
            return Self::System;
        };
        for pair in raw.split(';') {
            let Some((key, value)) = pair.trim().split_once('=') else {
                continue;
            };
            if key.trim() == COOKIE_NAME {
                return match value.trim() {
                    "light" => Self::Light,
                    "dark" => Self::Dark,
                    _ => Self::System,
                };
            }
        }
        Self::System
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn html_attr(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::Light => Some("light"),
            Self::Dark => Some("dark"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn parses_theme_cookie_from_headers() {
        let mut headers = HeaderMap::new();
        assert_eq!(Theme::from_headers(&headers), Theme::System);

        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("foo=1; theme=dark"),
        );
        assert_eq!(Theme::from_headers(&headers), Theme::Dark);

        headers.insert(header::COOKIE, HeaderValue::from_static("theme=light"));
        assert_eq!(Theme::from_headers(&headers), Theme::Light);

        headers.insert(header::COOKIE, HeaderValue::from_static("theme=invalid"));
        assert_eq!(Theme::from_headers(&headers), Theme::System);
    }
}
