pub mod links;

use maud::{DOCTYPE, Html, html};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

pub const STYLES_CSS: &str = include_str!("../dist/styles.css");
pub const EMBEDS_JS: &str = include_str!("../dist/embeds.js");

pub struct ArticleView<'a> {
    pub slug: Option<&'a str>,
    pub title: &'a str,
    pub published_at: Option<&'a str>,
    pub tags: &'a [String],
    pub html: Option<&'a str>,
    pub text: &'a str,
}

pub fn vt_style(kind: &str, slug: &str) -> String {
    let mut id = String::with_capacity(slug.len());
    for b in slug.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') {
            id.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(id, "_{b:02x}_");
        }
    }
    format!("view-transition-name: {kind}-{id}; view-transition-class: {kind};")
}

pub fn render_article(view: &ArticleView<'_>) -> Html {
    let title_style = view.slug.map(|s| vt_style("post-title", s));
    let date_style = view.slug.map(|s| vt_style("post-date", s));
    let tags_style = view.slug.map(|s| vt_style("post-tags", s));

    html! {
        article class="post-article" {
            header class="article-header" {
                @if let Some(published_at) = view.published_at {
                    time datetime=(published_at) style=[date_style] {
                        (published_at.get(..10).unwrap_or(published_at))
                    }
                }
                h1 style=[title_style] { (view.title) }
                @if !view.tags.is_empty() {
                    div class="tag-list" style=[tags_style] {
                        @for tag in view.tags {
                            @if view.slug.is_some() {
                                a   class="chip"
                                    href=({
                                        format!(
                                            "/?q={}",
                                            utf8_percent_encode(&format!("#{tag}"), NON_ALPHANUMERIC),
                                        )
                                    })
                                { "#" (tag) }
                            } @else {
                                span class="chip" { "#" (tag) }
                            }
                        }
                    }
                }
            }
            @if let Some(body) = view.html {
                // XSS-SAFETY: CMS stores only sanitized Typst output in this column.
                (Html::from_already_escaped(body.to_owned()))
            } @else {
                @for paragraph in view.text.replace("\r\n", "\n").split("\n\n") {
                    p class="post-body" { (paragraph) }
                }
            }
        }
    }
}

pub fn preview_document(view: &ArticleView<'_>, csp_nonce: &str) -> String {
    html! {
        (DOCTYPE)
        html lang="ja" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                // Only the built-in embed script can execute in the preview document.
                meta
                    http-equiv="Content-Security-Policy"
                    content=({
                        format!(
                            "script-src 'nonce-{csp_nonce}'; frame-src https:; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'",
                        )
                    });
                script nonce=(csp_nonce) { (Html::from_already_escaped_const(EMBEDS_JS)) }
                style { (Html::from_already_escaped_const(STYLES_CSS)) }
            }
            body {
                main { (render_article(view)) }
            }
        }
    }
    .into_string()
}
