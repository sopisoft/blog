use anyhow::{Result, anyhow, ensure};
use lol_html::{RewriteStrSettings, element, html_content::ContentType, rewrite_str};
use maud::{Html, html};
use url::Url;

pub fn expand(sanitized: &str) -> Result<String> {
    Ok(rewrite_str(
        sanitized,
        RewriteStrSettings::new().append_element_content_handler(element!(
            "div[data-blog-provider][data-blog-url]",
            |element| {
                let provider = element
                    .get_attribute("data-blog-provider")
                    .unwrap_or_default();
                let input = element.get_attribute("data-blog-url").unwrap_or_default();
                let markup = embed(&provider, &input.replace("&amp;", "&")).map_err(
                    |error| -> Box<dyn std::error::Error + Send + Sync> { error.into() },
                )?;
                element.replace(&markup.into_string(), ContentType::Html);
                Ok(())
            }
        )),
    )?)
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn embed(provider: &str, input: &str) -> Result<Html> {
    let url =
        Url::parse(input).map_err(|_| anyhow!("埋め込みには HTTPS の URL を指定してください"))?;
    ensure!(
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none(),
        "埋め込みにはサービスの HTTPS URL を指定してください"
    );
    let parts: Vec<_> = url.path().trim_matches('/').split('/').collect();
    match provider {
        "youtube" => {
            let id = match (url.host_str(), parts.as_slice()) {
                (Some("youtu.be"), [id]) => Some((*id).into()),
                (Some("youtube.com" | "www.youtube.com" | "m.youtube.com"), ["watch"]) => url
                    .query_pairs()
                    .find_map(|(key, value)| (key == "v").then(|| value.into_owned())),
                (
                    Some("youtube.com" | "www.youtube.com" | "m.youtube.com"),
                    ["shorts" | "live" | "embed", id],
                ) => Some((*id).into()),
                _ => None,
            }
            .filter(|id: &String| youtube_oembed::valid_video_id(id))
            .ok_or_else(|| anyhow!("youtube には YouTube の動画 URL を指定してください"))?;
            Ok(html! {
                blog-embed provider="youtube" {
                    figure class="blog-embed blog-embed-youtube" {
                        iframe src=(format!("https://www.youtube-nocookie.com/embed/{id}"))
                            title="YouTube 動画" referrerpolicy="strict-origin-when-cross-origin"
                            allow="encrypted-media; picture-in-picture; fullscreen" allowfullscreen {}
                        figcaption { a href=(format!("https://www.youtube.com/watch?v={id}")) target="_blank" rel="noopener noreferrer" { "YouTubeで開く" } }
                    }
                }
            })
        }
        "tweet" => {
            ensure!(
                matches!(
                    url.host_str(),
                    Some(
                        "x.com"
                            | "www.x.com"
                            | "twitter.com"
                            | "www.twitter.com"
                            | "mobile.twitter.com"
                    )
                ),
                "tweet には X の投稿 URL を指定してください"
            );
            let (account, id) = match parts.as_slice() {
                ["i", "web", "status", id] => ("i/web", *id),
                [account, "status", id] if account.len() <= 15 && identifier(account) => {
                    (*account, *id)
                }
                _ => return Err(anyhow!("tweet には X の投稿 URL を指定してください")),
            };
            ensure!(
                !id.is_empty() && id.len() <= 20 && id.bytes().all(|byte| byte.is_ascii_digit()),
                "X の投稿 ID が無効です"
            );
            Ok(html! {
                blog-embed provider="tweet" {
                    figure class="blog-embed blog-embed-tweet" {
                        iframe src=(format!("https://platform.twitter.com/embed/Tweet.html?id={id}&dnt=true&lang=ja"))
                            title="X の投稿" referrerpolicy="strict-origin-when-cross-origin" {}
                        figcaption { a href=(format!("https://x.com/{account}/status/{id}")) target="_blank" rel="noopener noreferrer" { "Twitterで開く" } }
                    }
                }
            })
        }
        "niconico" => {
            let id = match (url.host_str(), parts.as_slice()) {
                (
                    Some("nicovideo.jp" | "www.nicovideo.jp" | "embed.nicovideo.jp"),
                    ["watch", id],
                )
                | (Some("nico.ms"), [id]) => *id,
                _ => {
                    return Err(anyhow!(
                        "niconico にはニコニコ動画の URL を指定してください"
                    ));
                }
            };
            let digits = ["sm", "so", "nm"]
                .iter()
                .find_map(|prefix| id.strip_prefix(prefix))
                .unwrap_or(id);
            ensure!(
                !digits.is_empty()
                    && digits.len() <= 20
                    && digits.bytes().all(|byte| byte.is_ascii_digit()),
                "ニコニコ動画の動画 ID が無効です"
            );
            Ok(html! {
                blog-embed provider="niconico" {
                    figure class="blog-embed blog-embed-niconico" {
                        iframe src=(format!("https://embed.nicovideo.jp/watch/{id}"))
                            title="ニコニコ動画" referrerpolicy="strict-origin-when-cross-origin"
                            allow="encrypted-media; picture-in-picture; fullscreen" allowfullscreen {}
                        figcaption { a href=(format!("https://www.nicovideo.jp/watch/{id}")) target="_blank" rel="noopener noreferrer" { "ニコニコ動画で開く" } }
                    }
                }
            })
        }
        "iframe" => Ok(html! {
            blog-embed provider="iframe" {
                figure class="blog-embed blog-embed-iframe" {
                    iframe src=(url.as_str()) title="埋め込みページ" sandbox="allow-scripts"
                        referrerpolicy="no-referrer" {}
                    figcaption { a href=(url.as_str()) target="_blank" rel="noopener noreferrer" { "元のページを開く" } }
                }
            }
        }),
        _ => Err(anyhow!("対応していない埋め込みサービスです")),
    }
}
