use std::collections::HashMap;

use lol_html::{
    RewriteStrSettings, element, errors::RewritingError, html_content::ContentType, rewrite_str,
};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

#[derive(Clone)]
pub struct Target {
    pub slug: String,
    pub title: String,
}

pub fn resolve(html: &str, targets: &HashMap<String, Target>) -> Result<String, RewritingError> {
    rewrite_str(
        html,
        RewriteStrSettings::new().append_element_content_handler(element!(
            "a[data-blog-post]",
            |el| {
                let id = el.get_attribute("data-blog-post").unwrap_or_default();
                let auto_title = el.get_attribute("data-blog-post-auto").is_some();
                el.remove_attribute("data-blog-post");
                el.remove_attribute("data-blog-post-auto");
                if let Some(target) = targets.get(&id) {
                    let encoded = utf8_percent_encode(&target.slug, NON_ALPHANUMERIC).to_string();
                    el.set_attribute("href", &format!("/posts/{encoded}"))?;
                    if auto_title {
                        el.set_inner_content(&target.title, ContentType::Text);
                    }
                } else {
                    el.remove_attribute("href");
                    el.set_attribute("class", "broken-post-link")?;
                }
                Ok(())
            }
        )),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_immutable_post_id_to_latest_slug_and_title() -> Result<(), RewritingError> {
        let targets = HashMap::from([(
            "rust-vec".into(),
            Target {
                slug: "renamed-rust-slug".into(),
                title: "Rust と SQLite vec1".into(),
            },
        )]);
        let html = r##"<p>See <a href="#post:rust-vec" data-blog-post="rust-vec" data-blog-post-auto="1">rust-vec</a> and <a href="#post:rust-vec" data-blog-post="rust-vec">custom</a> and <a href="#post:missing" data-blog-post="missing" data-blog-post-auto="1">missing</a>.</p>"##;
        let out = resolve(html, &targets)?;
        assert!(
            out.contains(r#"<a href="/posts/renamed%2Drust%2Dslug">Rust と SQLite vec1</a>"#),
            "{out}"
        );
        assert!(
            out.contains(r#"<a href="/posts/renamed%2Drust%2Dslug">custom</a>"#),
            "{out}"
        );
        assert!(
            out.contains(r#"<a class="broken-post-link">missing</a>"#),
            "{out}"
        );
        Ok(())
    }
}
