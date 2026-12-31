use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::{Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use scraper::{Html, Selector};
use sha2::{Digest, Sha256};

use super::{Rendered, embeds, world::ArticleWorld};

pub fn sanitize_html(
    world: &ArticleWorld,
    ids: &HashSet<String>,
    output: &str,
) -> Result<Rendered> {
    let document = Html::parse_document(output);
    let body = document
        .select(&Selector::parse("body").unwrap())
        .next()
        .ok_or_else(|| anyhow::anyhow!("HTML に本文がありません"))?;
    let mut raster = HashMap::<Vec<u8>, String>::new();
    for file in world
        .files
        .values()
        .filter(|file| file.media.mime.starts_with("image/"))
    {
        if let Some(Ok(bytes)) = file.bytes.get() {
            let url = format!("/media/{}", file.media.id);
            let current = raster
                .entry(Sha256::digest(bytes.as_slice()).to_vec())
                .or_insert_with(|| url.clone());
            if url < *current {
                *current = url;
            }
        }
    }
    let unresolved = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&unresolved);
    let ids = ids.clone();
    let sanitized = ammonia::Builder::default()
        .add_url_schemes(["data"])
        .add_tag_attributes("div", ["data-blog-provider", "data-blog-url"])
        .add_tag_attributes("a", ["data-blog-post", "data-blog-post-auto"])
        // Keep Typst's MathML layout elements without HTML integration markup
        // such as annotation-xml, or arbitrary resource and event attributes.
        .add_tags([
            "math",
            "mi",
            "mn",
            "mo",
            "mrow",
            "mtext",
            "mspace",
            "mfrac",
            "msqrt",
            "mroot",
            "msub",
            "msup",
            "msubsup",
            "munder",
            "mover",
            "munderover",
            "mmultiscripts",
            "mprescripts",
            "none",
            "mtable",
            "mtr",
            "mtd",
            "mstyle",
            "mpadded",
            "mphantom",
        ])
        .add_tag_attributes("math", ["display"])
        .add_tag_attributes("mi", ["mathvariant", "displaystyle", "scriptlevel"])
        .add_tag_attributes("mrow", ["displaystyle", "scriptlevel"])
        .add_tag_attributes("mspace", ["width", "height", "depth", "scriptlevel"])
        .add_tag_attributes("mfrac", ["linethickness", "displaystyle", "scriptlevel"])
        .add_tag_attributes("mstyle", ["displaystyle", "scriptlevel", "mathvariant"])
        .add_tag_attributes("mpadded", ["width", "height", "depth", "lspace", "voffset"])
        .add_tag_attributes("mover", ["accent", "class"])
        .add_tag_attributes("munder", ["accentunder"])
        .add_tag_attributes("munderover", ["accent", "accentunder"])
        .add_tag_attributes("mtable", ["class"])
        .add_tag_attributes("mtd", ["class"])
        .add_tag_attributes(
            "mo",
            [
                "form",
                "fence",
                "separator",
                "lspace",
                "rspace",
                "stretchy",
                "symmetric",
                "minsize",
                "maxsize",
                "largeop",
                "movablelimits",
                "displaystyle",
                "scriptlevel",
            ],
        )
        .attribute_filter(move |element, attribute, value| {
            if value
                .get(..5)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("data:"))
            {
                if element != "img" || attribute != "src" {
                    return None;
                }
                if let Some((kind, data)) = value.split_once(",")
                    && matches!(
                        kind,
                        "data:image/png;base64"
                            | "data:image/jpeg;base64"
                            | "data:image/gif;base64"
                            | "data:image/webp;base64"
                    )
                    && let Ok(bytes) = STANDARD.decode(data)
                    && let Some(url) = raster.get(Sha256::digest(&bytes).as_slice())
                {
                    return Some(Cow::Owned(url.clone()));
                }
                flag.store(true, Ordering::Relaxed);
                return None;
            }
            if matches!(attribute, "src" | "href")
                && value.starts_with("/media/")
                && !ids.contains(value)
            {
                flag.store(true, Ordering::Relaxed);
                return None;
            }
            Some(Cow::Borrowed(value))
        })
        .clean(&body.inner_html())
        .to_string();
    ensure!(
        !unresolved.load(Ordering::Relaxed),
        "記事に追加した PNG・JPEG・GIF・WebP を画像として使用してください"
    );
    ensure!(sanitized.len() < 2_000_000, "生成した HTML が大きすぎます");
    let clean = Html::parse_fragment(&sanitized);
    let text = clean.root_element().text().collect::<Vec<_>>().join(" ");
    Ok(Rendered {
        html: embeds::expand(&sanitized)?,
        text,
    })
}
