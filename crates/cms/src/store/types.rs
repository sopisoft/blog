use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, PartialEq, Serialize)]
pub struct Media {
    pub id: String,
    pub name: String,
    pub mime: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Media {
    fn file_segment(&self) -> String {
        let name: String = self
            .name
            .chars()
            .map(|c| {
                if c.is_control()
                    || matches!(c, '/' | '\\' | ':' | '"' | '<' | '>' | '|' | '?' | '*')
                {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        match name.trim() {
            "" | "." | ".." => "file".into(),
            name => name.into(),
        }
    }

    pub fn suggested_path(&self) -> String {
        format!("assets/{}", self.file_segment())
    }

    pub fn virtual_path(&self) -> String {
        self.path
            .clone()
            .unwrap_or_else(|| format!("assets/{}/{}", self.id, self.file_segment()))
    }
}

#[derive(Clone, Deserialize, PartialEq, Serialize)]
pub struct Metadata {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url_slug: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub published_at: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub media: Vec<Media>,
}

impl Metadata {
    pub fn public_slug<'a>(&'a self, key: &'a str) -> &'a str {
        self.url_slug.as_deref().unwrap_or(key)
    }
}

#[derive(Clone)]
pub struct Article {
    pub metadata: Metadata,
    pub source: String,
}

#[derive(Serialize)]
pub struct HistoryEntry {
    pub id: String,
    pub date: String,
    pub action: &'static str,
}
