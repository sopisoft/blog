use std::{collections::HashMap, time::Duration};

use lol_html::{RewriteStrSettings, element, rewrite_str};
use moka::sync::Cache;
use uuid::Uuid;

const CACHE_CAPACITY: u64 = 50_000;

#[derive(Clone)]
pub struct ImageUrls {
    tokens: Cache<String, String>,
    by_image: Cache<String, String>,
}

impl ImageUrls {
    pub fn new(ttl: Duration) -> Self {
        Self {
            tokens: Cache::builder()
                .max_capacity(CACHE_CAPACITY)
                .time_to_live(ttl)
                .build(),
            by_image: Cache::builder()
                .max_capacity(CACHE_CAPACITY)
                .time_to_live(ttl)
                .build(),
        }
    }

    pub fn get(&self, token: &str) -> Option<String> {
        let id = self.tokens.get(token)?;
        let active = self.by_image.get(&id)?;
        (active == token).then_some(id)
    }

    fn issue(&self, id: &str) -> String {
        let token = self.by_image.get_with(id.to_owned(), || {
            let token = Uuid::new_v4().simple().to_string();
            self.tokens.insert(token.clone(), id.to_owned());
            token
        });
        if self.tokens.contains_key(&token) {
            return token;
        }
        let fresh = Uuid::new_v4().simple().to_string();
        self.tokens.insert(fresh.clone(), id.to_owned());
        self.by_image.insert(id.to_owned(), fresh.clone());
        fresh
    }

    pub fn rewrite(&self, html: &str) -> Result<String, lol_html::errors::RewritingError> {
        let mut tokens = HashMap::new();
        rewrite_str(
            html,
            RewriteStrSettings::new()
                .append_element_content_handler(element!("img[src]", |image| {
                    if let Some(src) = image.get_attribute("src")
                        && let Some(id) = src.strip_prefix("/media/")
                        && valid_id(id)
                    {
                        let token = tokens
                            .entry(id.to_owned())
                            .or_insert_with(|| self.issue(id));
                        image.set_attribute("src", &format!("/media/{token}"))?;
                    }
                    Ok(())
                }))
                .append_element_content_handler(element!("a[href]", |link| {
                    if link
                        .get_attribute("href")
                        .is_some_and(|href| href.starts_with("/media/"))
                    {
                        link.remove_and_keep_content();
                    }
                    Ok(())
                })),
        )
    }
}

pub fn valid_id(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_images_reuse_single_token_and_unwrap_download_links() {
        let urls = ImageUrls::new(Duration::from_secs(30 * 24 * 60 * 60));
        let id = "a".repeat(32);
        let other_id = "b".repeat(32);
        let html = format!(r#"<img src="/media/{id}"><a href="/media/{id}">Caption</a>"#);
        let first = urls.rewrite(&html).unwrap();
        let second = urls.rewrite(&html).unwrap();
        let token = first
            .split('"')
            .nth(1)
            .unwrap()
            .trim_start_matches("/media/");
        assert_eq!(urls.get(token).as_deref(), Some(id.as_str()));
        assert_eq!(first, second);
        assert!(!first.contains(&id));
        assert!(first.ends_with(">Caption"));
        assert!(urls.get(&id).is_none());
        assert_ne!(urls.issue(&id), urls.issue(&other_id));
    }

    #[test]
    fn image_tokens_expire_and_rotate() {
        let urls = ImageUrls::new(Duration::from_millis(10));
        let id = "a".repeat(32);
        let first = urls.issue(&id);
        assert_eq!(urls.get(&first).as_deref(), Some(id.as_str()));
        std::thread::sleep(Duration::from_millis(30));
        assert!(urls.get(&first).is_none());
        let rotated = urls.issue(&id);
        assert_ne!(first, rotated);
        assert_eq!(urls.get(&rotated).as_deref(), Some(id.as_str()));
    }
}
