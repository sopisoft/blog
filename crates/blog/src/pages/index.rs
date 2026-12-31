use maud::{Html, html};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::{
    db::{Feed, Post},
    theme::Theme,
};

use super::{OgMeta, breadcrumb, date, layout, search_form::search_form, tag_list, vt_style};

pub fn index(
    origin: &str,
    feed: Feed,
    posts: &[Post],
    raw_query: &str,
    active_tags: &[String],
    available_tags: &[String],
    theme: Theme,
) -> Html {
    let page_title = match feed {
        Feed::Articles => "Blog",
        Feed::Shorts => "ショート — Blog",
    };
    let description = match feed {
        Feed::Articles => "Blog の記事一覧",
        Feed::Shorts => "Blog のショート一覧",
    };
    let url = format!("{origin}{}", feed.path());
    let image = format!("{origin}/og/site.png");
    layout(
        page_title,
        Some(OgMeta {
            title: page_title,
            description,
            url: &url,
            image: &image,
            is_article: false,
            noindex: !raw_query.is_empty(),
        }),
        theme,
        html! {
            @if !raw_query.is_empty() { (breadcrumb(feed, "検索結果")) }
            section class="index-head" {
                div class="index-title-row" {
                    h1 { (feed.label()) }
                    @if !raw_query.is_empty() {
                        a class="filter-reset" href=(feed.path()) { "クリア" }
                    }
                }
                nav class="feed-tabs" aria-labelledby="feed-tabs-label" {
                    span id="feed-tabs-label" class="sr-only" { "表示切替" }
                    @for tab in [Feed::Articles, Feed::Shorts] {
                        a   class="feed-tab"
                            href=(tab.path())
                            data-history="replace"
                            aria-current=[if feed == tab { Some("page") } else { None }]
                        { (tab.label()) }
                    }
                }
                (search_form(feed, raw_query, available_tags))
            }
            @if posts.is_empty() {
                p class="empty-state" {
                    ({
                        if raw_query.is_empty() {
                            match feed {
                                Feed::Articles => "公開記事はまだありません。",
                                Feed::Shorts => "ショートはまだありません。",
                            }
                        } else {
                            "該当する記事がありません。"
                        }
                    })
                }
            } @else {
                ul class="post-list" {
                    @for post in posts {
                        @let visible_tags = post.display_tags();
                        li class="post-item" {
                            a   class="post-link"
                                href=({
                                    format!(
                                        "/posts/{}",
                                        utf8_percent_encode(&post.slug, NON_ALPHANUMERIC),
                                    )
                                })
                            {
                                span class="post-title" style=(vt_style("post-title", &post.slug)) {
                                    (post.title)
                                }
                                span class="post-meta" {
                                    (date(post))
                                    span class="arrow" aria-hidden="true" { "→" }
                                }
                            }
                            ({
                                tag_list(
                                    &visible_tags,
                                    feed.path(),
                                    Some((raw_query, active_tags)),
                                    Some(4),
                                    Some(&post.slug),
                                )
                            })
                        }
                    }
                }
            }
        },
    )
}
