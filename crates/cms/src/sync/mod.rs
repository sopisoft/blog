#[cfg(test)]
mod tests;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::{
    render,
    store::{Metadata, PUBLIC, Store},
};

pub(super) struct IndexedArticle {
    pub(super) id: String,
    pub(super) slug: String,
    pub(super) metadata: Metadata,
    pub(super) rendered: render::Rendered,
    pub(super) ogp_png: Vec<u8>,
}

pub fn initialize(store: &Store) -> Result<()> {
    blog_search::register_vec1();
    let db = Connection::open(&store.database)?;
    db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
    db.execute_batch(include_str!("../../../blog/migrations/0001_posts.sql"))?;
    db.execute_batch(include_str!("../../../blog/migrations/0002_cms.sql"))?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS cms_render_version (
            singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
            fingerprint TEXT NOT NULL
        );",
    )?;
    blog_search::initialize_schema(&db)?;
    Ok(())
}

pub fn indexed_revision(store: &Store) -> Result<Option<String>> {
    Ok(Connection::open(&store.database)?
        .query_row(
            "SELECT commit_id FROM cms_revision WHERE singleton = 1",
            [],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn pending(store: &Store) -> Result<bool> {
    match store.head(PUBLIC)? {
        Some(head) => needs_index(store, &head),
        None => Ok(false),
    }
}

pub(super) fn needs_index(store: &Store, head: &str) -> Result<bool> {
    let indexed: Option<bool> = Connection::open(&store.database)?
        .query_row(
            "SELECT commit_id = ?1 AND fingerprint = ?2
             FROM cms_revision JOIN cms_render_version USING (singleton)
             WHERE singleton = 1",
            [head, render::FINGERPRINT.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    Ok(indexed != Some(true))
}

pub async fn publish_pending(store: &Store) -> Result<()> {
    let Some(head) = store.head(PUBLIC)? else {
        return Ok(());
    };
    if !needs_index(store, &head)? {
        return Ok(());
    }

    let mut articles = Vec::new();
    for slug in store.slugs(&head)? {
        let article = store
            .article(&head, &slug)?
            .ok_or_else(|| anyhow::anyhow!("missing article {slug}"))?;
        for media in &article.metadata.media {
            anyhow::ensure!(
                store.media_dir().join(&media.id).is_file(),
                "添付ファイルが見つかりません"
            );
        }
        let rendered = render::render(&article, &store.media_dir()).await?;
        let title = article.metadata.title.clone();
        let description = article.metadata.description.clone();
        let date = article.metadata.published_at.clone();
        let tags = article.metadata.tags.clone();
        let ogp_png = tokio::task::spawn_blocking(move || {
            render::render_ogp(&title, description.as_deref(), date.as_deref(), &tags)
        })
        .await??;
        articles.push(IndexedArticle {
            id: slug.clone(),
            slug: article.metadata.public_slug(&slug).to_owned(),
            metadata: article.metadata,
            rendered,
            ogp_png,
        });
    }

    let site_ogp = tokio::task::spawn_blocking(render::render_site_ogp).await??;
    apply_snapshot(store, &head, articles, Some(&site_ogp))?;
    if let Some(embedder) = blog_search::GeminiEmbedder::from_env()
        && let Err(error) = blog_search::sync_embeddings(&store.database, &embedder).await
    {
        eprintln!("CMS embedding batch sync failed: {error:#}");
    }
    Ok(())
}

pub(super) fn apply_snapshot(
    store: &Store,
    head: &str,
    articles: Vec<IndexedArticle>,
    site_ogp: Option<&[u8]>,
) -> Result<()> {
    let mut db = Connection::open(&store.database)?;
    db.execute_batch("PRAGMA foreign_keys = ON;")?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "DELETE FROM posts WHERE slug IN (SELECT slug FROM cms_articles)",
        [],
    )?;
    tx.execute("DELETE FROM cms_og_images", [])?;
    if let Some(png) = site_ogp {
        tx.execute(
            "INSERT INTO cms_og_images (slug, png) VALUES ('__site__', ?1)",
            params![png],
        )?;
    }
    for IndexedArticle {
        id,
        slug,
        metadata: article,
        rendered,
        ogp_png,
    } in articles
    {
        tx.execute(
            "INSERT INTO posts (slug, title, body, published_at) VALUES (?1, ?2, ?3, ?4)",
            params![slug, article.title, rendered.text, article.published_at],
        )?;
        tx.execute(
            "INSERT INTO cms_articles (slug, html) VALUES (?1, ?2)",
            params![slug, rendered.html],
        )?;
        if !ogp_png.is_empty() {
            tx.execute(
                "INSERT INTO cms_og_images (slug, png) VALUES (?1, ?2)",
                params![slug, ogp_png],
            )?;
        }
        if let Some(description) = article.description
            && !description.is_empty()
        {
            tx.execute(
                "INSERT INTO cms_post_descriptions (slug, description) VALUES (?1, ?2)",
                params![slug, description],
            )?;
        }
        tx.execute(
            "INSERT INTO cms_article_ids (id, slug, title) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET slug = excluded.slug, title = excluded.title",
            params![id, slug, article.title],
        )?;
        for tag in article.tags {
            tx.execute(
                "INSERT OR IGNORE INTO cms_post_tags (slug, tag) VALUES (?1, ?2)",
                params![slug, tag],
            )?;
        }
        for media in article.media {
            tx.execute(
                "INSERT INTO cms_media (slug, id, name, mime) VALUES (?1, ?2, ?3, ?4)",
                params![slug, media.id, media.name, media.mime],
            )?;
        }
    }
    tx.execute("INSERT INTO cms_revision VALUES (1, ?1) ON CONFLICT(singleton) DO UPDATE SET commit_id=excluded.commit_id", [head])?;
    tx.execute(
        "INSERT INTO cms_render_version VALUES (1, ?1)
         ON CONFLICT(singleton) DO UPDATE SET fingerprint = excluded.fingerprint",
        [render::FINGERPRINT.as_str()],
    )?;
    tx.commit()?;
    Ok(())
}
