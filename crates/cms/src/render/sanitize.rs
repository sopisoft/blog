use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::{Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use lol_html::{RewriteStrSettings, element, rewrite_str};
use scraper::{Html, Selector};
use sha2::{Digest, Sha256};

use super::{Rendered, embeds, world::ArticleWorld};

const BLOCKED_ELEMENTS: &str = "script, iframe, frame, frameset, object, embed, applet, \
    base, meta, link, title, foreignobject, annotation-xml, \
    animate, animatemotion, animatetransform, set, mpath";

const URL_ATTRIBUTES: &[&str] = &[
    "href",
    "xlink:href",
    "src",
    "action",
    "formaction",
    "poster",
    "data",
];

enum AttrAction {
    Remove(String),
    Replace(String, String),
}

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

    let images_by_hash = collect_image_hashes(world);
    let unresolved = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&unresolved);
    let ids = ids.clone();

    let sanitized = rewrite_str(
        &body.inner_html(),
        RewriteStrSettings::new()
            .append_element_content_handler(element!(BLOCKED_ELEMENTS, |el| {
                el.remove();
                Ok(())
            }))
            .append_element_content_handler(element!("*", move |el| {
                let tag = el.tag_name();
                let actions =
                    filter_attributes(&tag, el.attributes(), &images_by_hash, &ids, &flag);
                for action in actions {
                    match action {
                        AttrAction::Remove(name) => el.remove_attribute(&name),
                        AttrAction::Replace(name, value) => {
                            let _ = el.set_attribute(&name, &value);
                        }
                    }
                }
                Ok(())
            })),
    )?;

    ensure!(
        !unresolved.load(Ordering::Relaxed),
        "記事に追加した PNG・JPEG・GIF・WebP・SVG を画像として使用してください"
    );
    ensure!(sanitized.len() < 2_000_000, "生成した HTML が大きすぎます");

    let clean = Html::parse_fragment(&sanitized);
    let text = clean.root_element().text().collect::<Vec<_>>().join(" ");
    Ok(Rendered {
        html: embeds::expand(&sanitized)?,
        text,
    })
}

fn collect_image_hashes(world: &ArticleWorld) -> HashMap<Vec<u8>, String> {
    let mut hashes = HashMap::<Vec<u8>, String>::new();
    for file in world
        .files
        .values()
        .filter(|file| file.media.mime.starts_with("image/"))
    {
        if let Some(Ok(bytes)) = file.bytes.get() {
            let url = format!("/media/{}", file.media.id);
            let current = hashes
                .entry(Sha256::digest(bytes.as_slice()).to_vec())
                .or_insert_with(|| url.clone());
            if url < *current {
                *current = url;
            }
        }
    }
    hashes
}

fn filter_attributes(
    tag: &str,
    attributes: &[lol_html::html_content::Attribute<'_>],
    images_by_hash: &HashMap<Vec<u8>, String>,
    ids: &HashSet<String>,
    unresolved: &AtomicBool,
) -> Vec<AttrAction> {
    let mut actions = Vec::new();
    for attr in attributes {
        let name = attr.name();
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("on") || lower == "srcdoc" {
            actions.push(AttrAction::Remove(name));
            continue;
        }
        if !URL_ATTRIBUTES.contains(&lower.as_str()) {
            continue;
        }
        let value = attr.value();
        let trimmed = value.trim_start_matches(|c: char| c.is_ascii_control() || c.is_whitespace());
        if has_scheme(trimmed, "javascript:") || has_scheme(trimmed, "vbscript:") {
            actions.push(AttrAction::Remove(name));
            continue;
        }
        if has_scheme(trimmed, "data:") {
            if tag.eq_ignore_ascii_case("img") && lower == "src" {
                if let Some(url) = resolve_data_image(trimmed, images_by_hash) {
                    actions.push(AttrAction::Replace(name, url));
                } else {
                    unresolved.store(true, Ordering::Relaxed);
                    actions.push(AttrAction::Remove(name));
                }
            } else {
                actions.push(AttrAction::Remove(name));
            }
            continue;
        }
        if matches!(lower.as_str(), "src" | "href")
            && trimmed.starts_with("/media/")
            && !ids.contains(trimmed)
        {
            unresolved.store(true, Ordering::Relaxed);
            actions.push(AttrAction::Remove(name));
        }
    }
    actions
}

fn has_scheme(value: &str, scheme: &str) -> bool {
    value
        .get(..scheme.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
}

fn resolve_data_image(value: &str, images_by_hash: &HashMap<Vec<u8>, String>) -> Option<String> {
    let (kind, data) = value.split_once(',')?;
    if !matches!(
        kind.to_ascii_lowercase().as_str(),
        "data:image/png;base64"
            | "data:image/jpeg;base64"
            | "data:image/gif;base64"
            | "data:image/webp;base64"
            | "data:image/svg+xml;base64"
    ) {
        return None;
    }
    let bytes = STANDARD.decode(data).ok()?;
    images_by_hash
        .get(Sha256::digest(&bytes).as_slice())
        .cloned()
}
