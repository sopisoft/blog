mod article;
mod index;
mod search_form;

use maud::{DOCTYPE, Html, html};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::{
    db::{Feed, Post},
    query,
    theme::Theme,
};

pub use article::article;
pub use index::index;

pub(super) struct OgMeta<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub url: &'a str,
    pub image: &'a str,
    pub is_article: bool,
    pub noindex: bool,
}

pub(super) fn layout(title: &str, og: Option<OgMeta<'_>>, theme: Theme, content: Html) -> Html {
    html! {
        (DOCTYPE)
        html lang="ja" data-theme=[theme.html_attr()] {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) }
                @if let Some(meta) = og {
                    @if meta.noindex {
                        meta name="robots" content="noindex, follow";
                    }
                    meta name="description" content=(meta.description);
                    link rel="canonical" href=(meta.url);
                    meta property="og:site_name" content="Blog";
                    meta
                        property="og:type"
                        content=(if meta.is_article { "article" } else { "website" });
                    meta property="og:title" content=(meta.title);
                    meta property="og:description" content=(meta.description);
                    meta property="og:url" content=(meta.url);
                    meta property="og:image" content=(meta.image);
                    meta property="og:image:width" content="1200";
                    meta property="og:image:height" content="630";
                    meta name="twitter:card" content="summary_large_image";
                    meta name="twitter:title" content=(meta.title);
                    meta name="twitter:description" content=(meta.description);
                    meta name="twitter:image" content=(meta.image);
                }
                link rel="icon" type="image/svg+xml" href="/favicon.svg";
                link rel="alternate" type="application/rss+xml" title="Blog RSS" href="/rss.xml";
                link rel="stylesheet" href="/assets/styles.css";
                script type="module" src="/assets/navigation.js" defer {}
            }
            body {
                header class="site-header" {
                    a class="brand" href="/" { "Blog" }
                    (theme_toggle(theme))
                }
                main { (content) }
            }
        }
    }
}

fn theme_toggle(theme: Theme) -> Html {
    let (label, next_hint, icon) = match theme {
        Theme::System => (
            "自動",
            "テーマ（クリックでライトに切替）",
            "<svg width=\"14\" height=\"14\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M12 3a9 9 0 0 0 0 18z\" fill=\"currentColor\"/></svg>",
        ),
        Theme::Light => (
            "ライト",
            "テーマ（クリックでダークに切替）",
            "<svg width=\"14\" height=\"14\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><circle cx=\"12\" cy=\"12\" r=\"4\"/><path d=\"M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41\"/></svg>",
        ),
        Theme::Dark => (
            "ダーク",
            "テーマ（クリックで自動に切替）",
            "<svg width=\"14\" height=\"14\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z\"/></svg>",
        ),
    };
    let title = format!("{label}{next_hint}");
    html! {
        blog-theme-toggle {
            button
                type="button"
                class="btn btn-secondary btn-sm btn-pill"
                data-theme=(theme.as_str())
                title=(title)
            {
                (Html::from_already_escaped_const(icon))
                span { (label) }
                span class="sr-only" { (next_hint) }
            }
        }
    }
}

pub(super) fn breadcrumb(feed: Feed, current: &str) -> Html {
    html! {
        nav class="breadcrumb" aria-labelledby="breadcrumb-label" {
            span id="breadcrumb-label" class="sr-only" { "パンくずリスト" }
            ol {
                li {
                    a href=(feed.path()) { (feed.label()) }
                }
                li {
                    span aria-current="page" { (current) }
                }
            }
        }
    }
}

pub fn message(text: &str, theme: Theme) -> Html {
    layout(
        text,
        None,
        theme,
        html! {
            h1 { (text) }
        },
    )
}

fn query_url(base_path: &str, q: &str) -> String {
    if q.is_empty() {
        base_path.into()
    } else {
        format!("{base_path}?q={}", utf8_percent_encode(q, NON_ALPHANUMERIC))
    }
}

pub(super) use blog::vt_style;

pub(super) fn tag_list(
    tags: &[String],
    base_path: &str,
    context: Option<(&str, &[String])>,
    limit: Option<usize>,
    slug: Option<&str>,
) -> Html {
    let shown = limit.map_or(tags.len(), |max| tags.len().min(max));
    let overflow = tags.len().saturating_sub(shown);
    let class = if limit.is_some() {
        "tag-list post-tags"
    } else {
        "tag-list"
    };
    let style = slug.map(|s| vt_style("post-tags", s));
    html! {
        div class=(class) style=[style] {
            @for tag in &tags[..shown] {
                @let active = context
                    .is_some_and(|(_, active)| {
                        active.iter().any(|t| t.eq_ignore_ascii_case(tag))
                    });
                @let next = match context {
                    Some((current, _)) => query::toggle_tag(current, tag),
                    None => format!("#{tag}"),
                };
                a   class=(if active { "chip chip-active" } else { "chip" })
                    href=(query_url(base_path, &next))
                { "#" (tag) }
            }
            @if overflow > 0 {
                span class="chip chip-more" {
                    span aria-hidden="true" { "+" (overflow) }
                    span class="sr-only" { "他" (overflow) "件のタグ" }
                }
            }
        }
    }
}

pub(super) fn date(post: &Post) -> Html {
    html! {
        time datetime=(post.published_at) style=(vt_style("post-date", &post.slug)) {
            (post.published_at.get(..10).unwrap_or(&post.published_at))
        }
    }
}
