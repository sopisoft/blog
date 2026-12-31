use rusqlite::Connection;

use super::{CMS_SCHEMA, Feed, SCHEMA, search_posts};

fn test_db() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(SCHEMA).unwrap();
    db.execute_batch(CMS_SCHEMA).unwrap();
    db.execute(
        "INSERT INTO posts (slug, title, published_at, body) VALUES
         ('rust-post', 'Rust Guide', '2026-01-15T00:00:00Z', 'Rust body'),
         ('pasta-post', 'Pasta Recipe', '2026-03-20T00:00:00Z', 'Pasta body')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO cms_post_tags (slug, tag) VALUES
         ('rust-post', 'Rust'),
         ('rust-post', 'SQLite'),
         ('pasta-post', 'SQLite')",
        [],
    )
    .unwrap();
    db
}

#[test]
fn evaluates_boolean_and_or_not_tag_and_date_queries() {
    let db = test_db();
    let run = |feed: Feed, q: &str| {
        let expr = crate::query::parse(q);
        search_posts(&db, feed, expr.as_ref(), None, 0.35)
            .unwrap()
            .into_iter()
            .map(|p| p.slug)
            .collect::<Vec<_>>()
    };

    assert_eq!(run(Feed::Articles, "#rust #sqlite"), vec!["rust-post"]);
    assert_eq!(
        run(Feed::Articles, "#rust OR Pasta"),
        vec!["pasta-post", "rust-post"]
    );
    assert_eq!(run(Feed::Articles, "#sqlite -#rust"), vec!["pasta-post"]);
    assert_eq!(
        run(
            Feed::Articles,
            "(#rust OR Pasta) since:2026-03-01 until:2026-03-31"
        ),
        vec!["pasta-post"]
    );

    db.execute(
        "INSERT INTO cms_post_tags (slug, tag) VALUES ('pasta-post', 'short')",
        [],
    )
    .unwrap();
    assert_eq!(run(Feed::Articles, ""), vec!["rust-post"]);
    assert_eq!(run(Feed::Shorts, ""), vec!["pasta-post"]);
}
