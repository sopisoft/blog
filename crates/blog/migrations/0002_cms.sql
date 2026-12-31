CREATE TABLE IF NOT EXISTS cms_articles (
    slug TEXT PRIMARY KEY REFERENCES posts(slug) ON DELETE CASCADE,
    html TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cms_media (
    slug TEXT NOT NULL REFERENCES cms_articles(slug) ON DELETE CASCADE,
    id TEXT NOT NULL,
    name TEXT NOT NULL,
    mime TEXT NOT NULL,
    PRIMARY KEY (slug, id)
);

CREATE INDEX IF NOT EXISTS cms_media_id ON cms_media(id);

CREATE TABLE IF NOT EXISTS cms_revision (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    commit_id TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cms_article_ids (
    id TEXT PRIMARY KEY NOT NULL,
    slug TEXT NOT NULL REFERENCES posts(slug) ON DELETE CASCADE,
    title TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cms_post_tags (
    slug TEXT NOT NULL REFERENCES posts(slug) ON DELETE CASCADE,
    tag TEXT NOT NULL,
    PRIMARY KEY (slug, tag)
);

CREATE INDEX IF NOT EXISTS cms_post_tags_tag ON cms_post_tags(tag);

CREATE TABLE IF NOT EXISTS cms_og_images (
    slug TEXT PRIMARY KEY NOT NULL,
    png BLOB NOT NULL
);

CREATE TABLE IF NOT EXISTS cms_post_descriptions (
    slug TEXT PRIMARY KEY REFERENCES posts(slug) ON DELETE CASCADE,
    description TEXT NOT NULL
);
