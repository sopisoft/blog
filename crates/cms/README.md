# CMS

## 起動と認証

ルートで `mise run`（または `mise run cms`）を実行します。開発時の既定ポートは UI が `3001`、API が `3002` です。

ローカルでは <http://localhost:3001/articles> からパスキーを登録できます。

### 本番の初回登録・復旧

1. `CMS_ORIGIN` に本番の HTTPS URL、`CMS_ENROLLMENT=setup`（復旧時は `recovery`）、`CMS_ENROLLMENT_SECRET` に 32 文字以上のランダム値を設定して起動します。
2. 15 分以内に本番 URL を開き、シークレットを入力してパスキーを登録します。
3. 登録後、`CMS_ENROLLMENT=closed` に戻し `CMS_ENROLLMENT_SECRET` を空にして再起動します。

## 保存先

- 原稿・履歴・添付ファイル: `cms-data/`（`cms.sqlite3`・`media/`）
- 公開記事・検索・OGP: `blog.sqlite3`
- パスキー・セッション: `auth.json`（Docker では `cms-auth` ボリューム）

## MCP

以下のいずれか（または両方）を設定すると `POST /mcp` が有効になります。両方未設定時は無効です。

- Bearer トークン認証: `CMS_MCP_TOKEN`（32 文字以上）
- Cloudflare Access JWT 認証（`Cf-Access-Jwt-Assertion`）:
  - `CMS_MCP_CF_TEAM_DOMAIN`（例: `https://<team>.cloudflareaccess.com`）
  - `CMS_MCP_CF_AUD`（Access アプリケーションの AUD タグ）
  - `CMS_MCP_CF_ALLOWED_USERS`（許可するメールアドレス、カンマ区切り）
