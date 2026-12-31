use serde_json::{Value, json};

pub fn definitions() -> Value {
    json!([
        {
            "name": "list_articles",
            "description": "List all CMS draft articles with their metadata and publication status.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "get_article",
            "description": "Read a draft article's Typst source, metadata, revision, and publication status.",
            "inputSchema": {
                "type": "object",
                "properties": { "slug": { "type": "string" } },
                "required": ["slug"]
            }
        },
        {
            "name": "create_article",
            "description": "Create a new draft article with a generated UUID. Public url_slug is optional and auto-generated if omitted.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "slug": { "type": "string" },
                    "title": { "type": "string" },
                    "description": { "type": "string" },
                    "source": { "type": "string" },
                    "tags": { "type": "array", "items": { "type": "string" } }
                }
            }
        },
        {
            "name": "save_article",
            "description": "Save edits to an existing draft article (requires current revision for optimistic concurrency).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "slug": { "type": "string" },
                    "revision": { "type": "string" },
                    "title": { "type": "string" },
                    "url_slug": { "type": "string" },
                    "description": { "type": "string" },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "source": { "type": "string" }
                },
                "required": ["slug", "revision"]
            }
        },
        {
            "name": "publish_article",
            "description": "Compile and publish a draft article to the public blog database.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "slug": { "type": "string" },
                    "revision": { "type": "string" }
                },
                "required": ["slug", "revision"]
            }
        },
        {
            "name": "search_posts",
            "description": "Search published posts in the blog SQLite database by keyword.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50 }
                },
                "required": ["query"]
            }
        }
    ])
}
