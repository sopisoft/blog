# Blog

- `crates/blog` — 公開サイト
- `crates/blog-search` — ハイブリッド検索
- `crates/cms` — CMS API（SQLite + Typst）
- `crates/cms-ui` — CMS UI（Vite RSC）

## 開発

```sh
cp .env.example .env
mise trust
mise install
mise run setup
mise run
```

個別に起動する場合は `mise run blog` または `mise run cms` を使います。

## Docker

```sh
cp .env.example .env
docker compose up -d
```

環境変数は [.env.example](.env.example) を参照してください。

## CMS

認証と運用の詳細は [CMS の README](crates/cms/README.md) を参照してください。
