use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};

use lol_html::{RewriteStrSettings, element, rewrite_str};
use moka::sync::Cache;
use uuid::Uuid;

const MAX_URLS_PER_IMAGE: usize = 32;
const CACHE_CAPACITY: u64 = 50_000;

type ImageQueue = Arc<Mutex<VecDeque<String>>>;

#[derive(Clone)]
pub struct ImageUrls {
    tokens: Cache<String, String>,
    by_image: Cache<String, ImageQueue>,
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
                .time_to_idle(ttl)
                .build(),
        }
    }

    pub fn get(&self, token: &str) -> Option<String> {
        let id = self.tokens.get(token)?;
        let active = self.by_image.get(&id)?;
        // A token also loses validity if its image queue was evicted.
        active
            .lock()
            .unwrap()
            .iter()
            .any(|active_token| active_token == token)
            .then_some(id)
    }

    fn issue(&self, id: &str) -> String {
        let active = self.by_image.get_with(id.to_owned(), ImageQueue::default);
        let mut active = active.lock().unwrap();
        active.retain(|token| self.tokens.contains_key(token));
        if active.len() >= MAX_URLS_PER_IMAGE
            && let Some(token) = active.back()
        {
            return token.clone();
        }

        let token = Uuid::new_v4().simple().to_string();
        self.tokens.insert(token.clone(), id.to_owned());
        active.push_back(token.clone());
        token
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
    fn public_images_use_fresh_tokens_and_internal_download_links_are_unwrapped() {
        let urls = ImageUrls::new(Duration::from_mins(10));
        let id = "a".repeat(32);
        let html = format!(r#"<img src="/media/{id}"><a href="/media/{id}">Caption</a>"#);
        let first = urls.rewrite(&html).unwrap();
        let second = urls.rewrite(&html).unwrap();
        let token = first
            .split('"')
            .nth(1)
            .unwrap()
            .trim_start_matches("/media/");
        let image = urls.get(token).unwrap();
        assert_eq!(image, id);
        assert_ne!(first, second);
        assert!(!first.contains(&id));
        assert!(first.ends_with(">Caption"));
        assert!(urls.get(&id).is_none());
    }

    #[test]
    fn issuing_at_the_limit_reuses_the_newest_url_without_revoking_existing_urls() {
        let urls = ImageUrls::new(Duration::from_mins(10));
        let id = "a".repeat(32);
        let other = urls.issue(&"b".repeat(32));
        let tokens: Vec<_> = (0..MAX_URLS_PER_IMAGE).map(|_| urls.issue(&id)).collect();
        assert_eq!(
            tokens
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            MAX_URLS_PER_IMAGE
        );
        assert_eq!(urls.issue(&id), *tokens.last().unwrap());
        for token in tokens {
            assert_eq!(urls.get(&token).as_deref(), Some(id.as_str()));
        }
        assert!(urls.get(&other).is_some());
    }

    #[test]
    fn image_tokens_expire() {
        let urls = ImageUrls::new(Duration::from_millis(1));
        let output = urls
            .rewrite(&format!(r#"<img src="/media/{}">"#, "a".repeat(32)))
            .unwrap();
        let token = output
            .split('"')
            .nth(1)
            .unwrap()
            .trim_start_matches("/media/");
        std::thread::sleep(Duration::from_millis(20));
        assert!(urls.get(token).is_none());
    }
}
