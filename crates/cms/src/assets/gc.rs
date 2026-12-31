use std::collections::HashSet;

use anyhow::Result;
use axum::http::StatusCode;
use rusqlite::Connection;

use crate::{WebError, missing, store::Store};

use super::{
    graph::graph,
    paths::{conflict, valid_id},
    storage::queue_and_delete,
};

pub fn delete_unused(store: &Store, id: &str) -> Result<StatusCode, WebError> {
    if !valid_id(id) {
        return Err(missing());
    }
    let item = graph(store)?.remove(id).ok_or_else(missing)?;
    let indexed = (|| -> Result<bool> {
        Ok(Connection::open(&store.database)?.query_row(
            "SELECT EXISTS(SELECT 1 FROM cms_media WHERE id = ?1)",
            [id],
            |row| row.get(0),
        )?)
    })()?;
    if indexed || !item.articles.is_empty() {
        return Err(conflict(
            "この記事や別の記事、過去の版から参照されているファイルは削除できません。",
        ));
    }
    Ok(queue_and_delete(store, id)?)
}

pub fn gc(store: &Store) -> Result<usize> {
    let indexed: HashSet<String> = {
        let db = Connection::open(&store.database)?;
        let mut stmt = db.prepare("SELECT DISTINCT id FROM cms_media")?;
        stmt.query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    let unreachable: Vec<String> = graph(store)?
        .into_iter()
        .filter(|(id, item)| {
            valid_id(id) && item.superseded && item.articles.is_empty() && !indexed.contains(id)
        })
        .map(|(id, _)| id)
        .collect();
    let mut removed = 0;
    for id in unreachable {
        if queue_and_delete(store, &id)? == StatusCode::NO_CONTENT {
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::{
        assets::{
            graph::{asset, is_latest_visible},
            storage::{db, deletion_pending, initialize, mark_superseded, persist_binary},
        },
        store::DRAFTS,
        sync,
    };

    use super::*;

    #[test]
    fn only_binaries_without_current_or_historical_references_can_be_deleted() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let store = Store {
            directory: directory.path().to_owned(),
            database: directory.path().join("blog.sqlite3"),
        };
        store.initialize()?;
        sync::initialize(&store)?;
        initialize(&store)?;
        let register = |id: &str| -> Result<()> {
            fs::write(store.media_dir().join(id), b"test")?;
            db(&store)?.execute(
                "INSERT INTO binaries (id, name, mime, superseded) VALUES (?1, 'file.zip', 'application/octet-stream', 0)",
                [id],
            )?;
            Ok(())
        };

        let unused = "a".repeat(32);
        let used = "b".repeat(32);
        register(&unused)?;
        register(&used)?;
        let mut article = crate::store::Article {
            metadata: crate::store::Metadata {
                url_slug: None,
                description: None,
                title: "article".into(),
                published_at: None,
                tags: Vec::new(),
                media: vec![asset(&store, &used)?.unwrap()],
            },
            source: String::new(),
        };
        store.change(DRAFTS, "article", Some(&article), "Attach")?;
        assert!(
            matches!(delete_unused(&store, &used), Err(error) if error.0 == StatusCode::CONFLICT)
        );
        article.metadata.media.clear();
        store.change(DRAFTS, "article", Some(&article), "Detach")?;
        assert!(
            matches!(delete_unused(&store, &used), Err(error) if error.0 == StatusCode::CONFLICT)
        );
        assert!(store.media_dir().join(&used).is_file());

        assert!(matches!(
            delete_unused(&store, &unused),
            Ok(StatusCode::NO_CONTENT)
        ));
        assert!(!store.media_dir().join(&unused).exists());
        assert!(asset(&store, &unused)?.is_none());
        Ok(())
    }

    #[test]
    fn startup_finishes_previously_queued_binary_deletion() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let store = Store {
            directory: directory.path().to_owned(),
            database: directory.path().join("blog.sqlite3"),
        };
        store.initialize()?;
        initialize(&store)?;
        let id = "a".repeat(32);
        fs::write(store.media_dir().join(&id), b"pending")?;
        db(&store)?.execute("INSERT INTO binary_deletions VALUES (?1)", [&id])?;
        assert!(deletion_pending(&store, &id)?);
        initialize(&store)?;
        assert!(!store.media_dir().join(&id).exists());
        assert!(!deletion_pending(&store, &id)?);
        Ok(())
    }

    #[test]
    fn superseded_and_history_only_binaries_are_hidden_from_library() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let store = Store {
            directory: directory.path().to_owned(),
            database: directory.path().join("blog.sqlite3"),
        };
        store.initialize()?;
        sync::initialize(&store)?;
        initialize(&store)?;

        let old_id = persist_binary(&store, "lib.typ", b"v1")?;
        let new_id = persist_binary(&store, "lib.typ", b"v2")?;
        mark_superseded(&store, &old_id)?;

        let visible: Vec<_> = graph(&store)?
            .into_values()
            .filter(is_latest_visible)
            .map(|item| item.binary.id)
            .collect();
        assert_eq!(visible, vec![new_id]);
        Ok(())
    }

    #[test]
    fn content_addressed_uploads_deduplicate_identical_bytes() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let store = Store {
            directory: directory.path().to_owned(),
            database: directory.path().join("blog.sqlite3"),
        };
        store.initialize()?;
        sync::initialize(&store)?;
        initialize(&store)?;

        let first = persist_binary(&store, "a.typ", b"#let x = 1\n")?;
        let second = persist_binary(&store, "b.typ", b"#let x = 1\n")?;
        assert_eq!(first, second);
        assert_eq!(fs::read_dir(store.media_dir())?.count(), 1);
        Ok(())
    }

    #[test]
    fn gc_removes_unreferenced_superseded_binaries_and_keeps_live_ones() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let store = Store {
            directory: directory.path().to_owned(),
            database: directory.path().join("blog.sqlite3"),
        };
        store.initialize()?;
        sync::initialize(&store)?;
        initialize(&store)?;

        let old_id = persist_binary(&store, "lib.typ", b"v0")?;
        let uploaded_unassigned = persist_binary(&store, "keep.png", b"not-yet-attached")?;
        mark_superseded(&store, &old_id)?;

        let mut article = crate::store::Article {
            metadata: crate::store::Metadata {
                url_slug: None,
                description: None,
                title: "article".into(),
                published_at: None,
                tags: Vec::new(),
                media: vec![asset(&store, &old_id)?.unwrap()],
            },
            source: String::new(),
        };
        store.change(DRAFTS, "article", Some(&article), "Save")?;
        assert_eq!(gc(&store)?, 0);
        assert!(store.media_dir().join(&old_id).is_file());

        let latest_id = persist_binary(&store, "lib.typ", b"latest")?;
        article.metadata.media = vec![asset(&store, &latest_id)?.unwrap()];
        for i in 0..=crate::store::HISTORY_LIMIT {
            article.source = format!("body {i}");
            store.change(DRAFTS, "article", Some(&article), "Save")?;
        }

        assert_eq!(gc(&store)?, 1);
        assert!(!store.media_dir().join(&old_id).exists());
        assert!(store.media_dir().join(&latest_id).is_file());
        assert!(store.media_dir().join(&uploaded_unassigned).is_file());
        Ok(())
    }
}
