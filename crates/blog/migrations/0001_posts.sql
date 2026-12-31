CREATE TABLE IF NOT EXISTS posts (
    slug TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    published_at TEXT
);

CREATE INDEX IF NOT EXISTS posts_published_at ON posts (published_at DESC, slug);
