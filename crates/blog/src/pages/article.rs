use maud::{Html, html};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::{
    db::{Detail, Feed},
    feeds,
    theme::Theme,
};

use super::{OgMeta, breadcrumb, layout};

pub fn article(origin: &str, detail: &Detail, theme: Theme) -> Html {
    let post = &detail.post;
    let feed = if post.is_short() {
        Feed::Shorts
    } else {
        Feed::Articles
    };
    let visible_tags = post.display_tags();
    let encoded_slug = utf8_percent_encode(&post.slug, NON_ALPHANUMERIC).to_string();
    let url = format!("{origin}/posts/{encoded_slug}");
    let image = format!("{origin}/og/{encoded_slug}.png");
    let description = detail
        .description
        .clone()
        .unwrap_or_else(|| feeds::excerpt(&detail.text, 140));
    layout(
        &format!("{} — Blog", post.title),
        Some(OgMeta {
            title: &post.title,
            description: if description.is_empty() {
                &post.title
            } else {
                &description
            },
            url: &url,
            image: &image,
            is_article: true,
            noindex: false,
        }),
        theme,
        html! {
            (breadcrumb(feed, &post.title))
            ({
                blog::render_article(
                    &blog::ArticleView {
                        slug: Some(&post.slug),
                        title: &post.title,
                        published_at: Some(&post.published_at),
                        tags: &visible_tags,
                        html: detail.html.as_deref(),
                        text: &detail.text,
                    },
                )
            })
        },
    )
}
