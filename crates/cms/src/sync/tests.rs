use anyhow::Result;
use rusqlite::Connection;

use super::{IndexedArticle, apply_snapshot, indexed_revision, initialize, needs_index};
use crate::{
    render,
    store::{Metadata, PUBLIC, Store},
};

fn article(slug: &str, version: &str) -> IndexedArticle {
    IndexedArticle {
        id: slug.into(),
        slug: slug.into(),
        metadata: Metadata {
            url_slug: None,
            description: None,
            title: version.into(),
            published_at: Some("2026-01-01T00:00:00Z".into()),
            tags: Vec::new(),
            media: Vec::new(),
        },
        rendered: render::Rendered {
            html: format!("<p>{version}</p>"),
            text: version.into(),
        },
        ogp_png: Vec::new(),
    }
}

#[test]
fn missing_or_changed_renderer_requires_reindexing_the_same_commit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let store = Store {
        directory: dir.path().into(),
        database: dir.path().join("blog.sqlite3"),
    };
    initialize(&store)?;
    let db = Connection::open(&store.database)?;
    db.execute("INSERT INTO cms_revision VALUES (1, 'same')", [])?;
    assert!(needs_index(&store, "same")?);
    apply_snapshot(&store, "same", vec![article("existing", "original")], None)?;
    assert!(!needs_index(&store, "same")?);
    db.execute("UPDATE cms_render_version SET fingerprint = 'old'", [])?;
    assert!(needs_index(&store, "same")?);
    apply_snapshot(&store, "same", vec![article("existing", "updated")], None)?;
    assert!(!needs_index(&store, "same")?);
    let html: String = db.query_row("SELECT html FROM cms_articles", [], |row| row.get(0))?;
    assert_eq!(html, "<p>updated</p>");
    Ok(())
}

#[test]
fn failed_index_update_preserves_previous_publication() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let store = Store {
        directory: dir.path().into(),
        database: dir.path().join("blog.sqlite3"),
    };
    initialize(&store)?;
    apply_snapshot(&store, "old", vec![article("existing", "original")], None)?;
    let db = Connection::open(&store.database)?;
    db.execute(
        "INSERT INTO posts(slug, title, body) VALUES ('legacy', 'legacy', 'legacy')",
        [],
    )?;
    assert!(
        apply_snapshot(
            &store,
            "new",
            vec![
                article("existing", "replacement"),
                article("legacy", "conflict")
            ],
            None,
        )
        .is_err()
    );
    let title: String = db.query_row(
        "SELECT title FROM posts WHERE slug = 'existing'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(title, "original");
    assert_eq!(indexed_revision(&store)?.as_deref(), Some("old"));
    Ok(())
}

#[tokio::test]
#[ignore = "seeds demo articles into the local dev cms-data and blog.sqlite3"]
async fn seed_vector_search_demo_articles() -> Result<()> {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let store = Store {
        directory: std::env::var_os("CMS_DATA_DIR")
            .map(std::path::PathBuf::from)
            .map(|p| if p.is_absolute() { p } else { root.join(p) })
            .unwrap_or_else(|| root.join("cms-data")),
        database: std::env::var_os("DATABASE_PATH")
            .map(std::path::PathBuf::from)
            .map(|p| if p.is_absolute() { p } else { root.join(p) })
            .unwrap_or_else(|| root.join("blog.sqlite3")),
    };
    store.initialize()?;
    initialize(&store)?;
    let demos = [
        (
            "rust-vec",
            "Rust と SQLite vec1",
            "= Rust と SQLite vec1\n\nRust から SQLite の vec1 仮想テーブルを使ってベクトル検索する。\n\nGemini Embedding 2 で 768 次元に圧縮したベクトルを保存し、コサイン距離で類似記事を検索できる。\n",
        ),
        (
            "pasta",
            "ペペロンチーノの作り方",
            "= ペペロンチーノの作り方\n\nにんにくと唐辛子をオリーブオイルで弱火でじっくり炒め、茹で汁で乳化させてパスタを和える。\n",
        ),
    ];
    for (slug, title, source) in demos {
        let mut article = crate::store::Article {
            metadata: Metadata {
                url_slug: None,
                description: None,
                title: title.into(),
                published_at: None,
                tags: Vec::new(),
                media: Vec::new(),
            },
            source: source.into(),
        };
        store.change(crate::store::DRAFTS, slug, Some(&article), "Save")?;
        article.metadata.published_at = Some("2026-12-30T00:00:00Z".into());
        store.change(PUBLIC, slug, Some(&article), "Publish")?;
    }
    let head = store.head(PUBLIC)?.expect("published head");
    let mut indexed = Vec::new();
    for slug in store.slugs(&head)? {
        if let Some(article) = store.article(&head, &slug)? {
            let body = article.source.clone();
            let html = format!("<p>{}</p>", body.trim().replace('\n', "<br>"));
            indexed.push(IndexedArticle {
                id: slug.clone(),
                slug: article.metadata.public_slug(&slug).to_owned(),
                metadata: article.metadata,
                rendered: render::Rendered { html, text: body },
                ogp_png: Vec::new(),
            });
        }
    }
    apply_snapshot(&store, &head, indexed, None)?;
    if let Some(embedder) = blog_search::GeminiEmbedder::from_env() {
        let count = blog_search::sync_embeddings(&store.database, &embedder).await?;
        eprintln!(
            "indexed {count} embeddings into {}",
            store.database.display()
        );
    }
    Ok(())
}
