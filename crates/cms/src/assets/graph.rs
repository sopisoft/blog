use std::collections::BTreeMap;

use anyhow::Result;
use rusqlite::OptionalExtension;
use serde::Serialize;

use crate::{
    store::{DRAFTS, Media, Store},
    sync,
};

use super::storage::db;

#[derive(Clone, Default, Serialize)]
pub struct Usage {
    pub draft: Option<String>,
    pub published: Option<String>,
    pub history: bool,
}

pub struct LibraryAsset {
    pub binary: Media,
    pub articles: BTreeMap<String, Usage>,
    pub superseded: bool,
    pub folder: String,
}

fn inventory(store: &Store) -> Result<BTreeMap<String, LibraryAsset>> {
    let db = db(store)?;
    let mut statement = db.prepare("SELECT id, name, mime, superseded, folder FROM binaries")?;
    let assets = statement
        .query_map([], |row| {
            Ok((
                Media {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    mime: row.get(2)?,
                    path: None,
                },
                row.get::<_, i64>(3)? != 0,
                row.get::<_, String>(4)?,
            ))
        })?
        .map(|result| {
            result.map(|(binary, superseded, folder)| {
                (
                    binary.id.clone(),
                    LibraryAsset {
                        binary,
                        articles: BTreeMap::new(),
                        superseded,
                        folder,
                    },
                )
            })
        })
        .collect::<rusqlite::Result<_>>()?;
    Ok(assets)
}

fn record(
    graph: &mut BTreeMap<String, LibraryAsset>,
    slug: &str,
    mut binary: Media,
    set: impl FnOnce(&mut Usage),
) {
    binary.path = None;
    let entry = graph
        .entry(binary.id.clone())
        .or_insert_with(|| LibraryAsset {
            binary,
            articles: BTreeMap::new(),
            superseded: false,
            folder: String::new(),
        });
    set(entry.articles.entry(slug.to_owned()).or_default());
}

pub fn is_latest_visible(item: &LibraryAsset) -> bool {
    if item.superseded {
        return false;
    }
    if item.articles.is_empty() {
        return true;
    }
    item.articles
        .values()
        .any(|usage| usage.draft.is_some() || usage.published.is_some())
}

pub fn graph(store: &Store) -> Result<BTreeMap<String, LibraryAsset>> {
    let mut graph = inventory(store)?;
    for (slug, snapshot) in store.asset_history()? {
        for item in snapshot.media {
            record(&mut graph, &slug, item, |usage| usage.history = true);
        }
    }
    for (reference, draft) in [
        (Some(DRAFTS.to_owned()), true),
        (sync::indexed_revision(store)?, false),
    ] {
        if let Some(reference) = reference {
            for slug in store.slugs(&reference)? {
                if let Some(article) = store.article(&reference, &slug)? {
                    for item in article.metadata.media {
                        let path = item.virtual_path();
                        record(&mut graph, &slug, item, |usage| {
                            if draft {
                                usage.draft = Some(path)
                            } else {
                                usage.published = Some(path)
                            }
                        });
                    }
                }
            }
        }
    }
    Ok(graph)
}

pub fn asset(store: &Store, id: &str) -> Result<Option<Media>> {
    let existing = db(store)?
        .query_row("SELECT name, mime FROM binaries WHERE id=?1", [id], |row| {
            Ok(Media {
                id: id.to_owned(),
                name: row.get(0)?,
                mime: row.get(1)?,
                path: None,
            })
        })
        .optional()?;
    Ok(match existing {
        Some(asset) => Some(asset),
        None => graph(store)?.remove(id).map(|entry| entry.binary),
    })
}
