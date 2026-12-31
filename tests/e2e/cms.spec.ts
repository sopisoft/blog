import { type ChildProcess, spawn } from 'node:child_process';
import { copyFileSync, mkdtempSync, rmSync, unlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { expect, test } from '@playwright/test';

const ROOT = resolve(import.meta.dirname, '../..');
const UI_PORT = 13101;
const API_PORT = 13102;
const ORIGIN = `http://localhost:${UI_PORT}`;

// Minimal valid 1x1 transparent PNG.
const TINY_PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
  'base64'
);

async function waitForPort(url: string, timeoutMs = 15_000): Promise<void> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(url);
      if (res.status < 500) return;
    } catch {
      // Server not listening yet.
    }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`Timed out waiting for ${url}`);
}

test.describe('CMS E2E (Mantine + Monaco + Tinymist LSP)', () => {
  let workdir = '';
  let apiProc: ChildProcess | null = null;
  let uiProc: ChildProcess | null = null;

  test.beforeAll(async () => {
    workdir = mkdtempSync(join(tmpdir(), 'blog-cms-e2e-'));
    const env = {
      ...process.env,
      CMS_PORT: String(UI_PORT),
      CMS_BACKEND_PORT: String(API_PORT),
      CMS_ORIGIN: ORIGIN,
      CMS_IP: '127.0.0.1',
      CMS_UI_IP: '127.0.0.1',
      CMS_API_URL: `http://127.0.0.1:${API_PORT}`,
      CMS_DATA_DIR: join(workdir, 'cms-data'),
      CMS_AUTH_PATH: join(workdir, 'auth.json'),
      DATABASE_PATH: join(workdir, 'blog.sqlite3'),
    };

    const targetDir = process.env.CARGO_TARGET_DIR ? resolve(ROOT, process.env.CARGO_TARGET_DIR) : join(ROOT, 'target');
    const binary = join(targetDir, 'debug/cms');
    const runningBinary = process.platform === 'linux' ? join(workdir, 'cms') : binary;
    if (runningBinary !== binary) copyFileSync(binary, runningBinary);
    apiProc = spawn(runningBinary, [], {
      cwd: ROOT,
      env,
      stdio: ['ignore', 'pipe', 'pipe'],
    });

    uiProc = spawn('node', ['start.ts'], {
      cwd: join(ROOT, 'crates/cms-ui'),
      env,
      stdio: ['ignore', 'pipe', 'pipe'],
    });

    await Promise.all([waitForPort(`http://127.0.0.1:${API_PORT}/auth`), waitForPort(`${ORIGIN}/auth`)]);
    // Simulate Cargo replacing the executable while the API is still running.
    if (runningBinary !== binary) unlinkSync(runningBinary);
  });

  test.afterAll(async () => {
    apiProc?.kill('SIGTERM');
    uiProc?.kill('SIGTERM');
    if (workdir) {
      rmSync(workdir, { recursive: true, force: true });
    }
  });

  test('passkey registration, Monaco + Tinymist LSP editing, media library, and publish flow', async ({
    page,
    context,
  }) => {
    // Enable virtual WebAuthn authenticator via CDP.
    const cdp = await context.newCDPSession(page);
    await cdp.send('WebAuthn.enable');
    await cdp.send('WebAuthn.addVirtualAuthenticator', {
      options: {
        protocol: 'ctap2',
        transport: 'internal',
        hasResidentKey: true,
        hasUserVerification: true,
        isUserVerified: true,
      },
    });

    // 1. Register passkey and reach Articles dashboard.
    await page.goto(`${ORIGIN}/articles`);
    await expect(page.getByRole('button', { name: 'パスキーを登録' })).toBeVisible();
    await page.getByRole('button', { name: 'パスキーを登録' }).click();
    await expect(page.getByRole('heading', { name: '記事' })).toBeVisible();

    // 2. Create a new article (UUID id and slug are auto-generated).
    await page.locator('input[name="title"]').fill('E2E ポスト');
    await page.getByRole('button', { name: '新規記事' }).click();
    await expect(page).toHaveURL(new RegExp(`^${ORIGIN}/articles/[0-9a-f-]{36}$`));
    const articleUrl = page.url();
    const articleId = articleUrl.split('/').pop() ?? '';

    await expect(page.locator('[data-files]').getByText('builtin.typ', { exact: true })).toBeVisible();
    const builtin = await page.request.get(`${ORIGIN}/media/builtin.typ`);
    expect(builtin.ok()).toBe(true);
    expect(await builtin.text()).toContain('#let youtube(url)');
    await page.locator('[data-files]').getByText('builtin.typ', { exact: true }).click();
    await expect(page.locator('[data-active-file="builtin.typ"]')).toBeVisible();
    await expect(page.getByText('読み取り専用', { exact: true })).toBeVisible();
    await expect(page.locator('.monaco-editor .view-lines')).toContainText('youtube(url)');
    await expect(page.getByRole('button', { name: 'ファイルを保存' })).toHaveCount(0);
    await page.getByRole('button', { name: 'main.typ に戻る' }).click();

    // 3. Verify Monaco Editor loads and Tinymist LSP connects.
    const monaco = page.locator('[data-editor] .monaco-editor');
    await expect(monaco).toBeVisible();
    await expect(page.locator('[data-lsp-status="ready"]')).toBeVisible({ timeout: 15_000 });

    // 4. Trigger Tinymist LSP diagnostic with an undefined variable.
    await monaco.click();
    await page.keyboard.insertText('= E2E テスト\n\n#unknown_symbol');
    await expect(page.locator('.squiggly-error')).toBeVisible({ timeout: 10_000 });

    // 5. Fix content and verify diagnostic clears and live preview renders.
    await page.keyboard.press('Control+a');
    await page.keyboard.press('Backspace');
    await page.keyboard.insertText('= E2E テスト\n\nこんにちは *Typst*!');
    await expect(page.locator('.squiggly-error')).toHaveCount(0, { timeout: 10_000 });
    const previewFrame = page.frameLocator('iframe[title="記事のプレビュー"]');
    await expect(previewFrame.locator('body')).toContainText('E2E テスト', { timeout: 10_000 });
    await expect(previewFrame.locator('body')).toContainText('こんにちは');

    // 6. Save draft and inspect History drawer.
    await page.getByRole('button', { name: '下書き保存' }).click();
    await expect(page.locator('[data-editor-dirty-text]')).toHaveCount(0);
    await page.locator('[data-open-history]').click();
    await expect(page.getByText('保存', { exact: true })).toBeVisible();
    const inspectLink = page.getByRole('link', { name: '内容を確認' }).first();
    await expect(inspectLink).toBeVisible();
    await inspectLink.click();
    await expect(page.locator('[data-history-diff] .monaco-diff-editor')).toBeVisible({ timeout: 10_000 });
    await page.getByRole('link', { name: '編集に戻る' }).click();
    await expect(page).toHaveURL(articleUrl);
    await expect(monaco).toBeVisible();
    await expect(page.locator('[data-lsp-status="ready"]')).toBeVisible({ timeout: 15_000 });

    // Verify index page exposes the UUID copy button.
    await page.goto(`${ORIGIN}/articles`);
    await expect(page.locator(`[data-copy-id="${articleId}"]`)).toBeVisible();
    await page.goto(articleUrl);
    await expect(monaco).toBeVisible();
    await expect(page.locator('[data-lsp-status="ready"]')).toBeVisible({ timeout: 15_000 });

    // 7. Upload PNG binary, attach to article, and insert reference.
    await page.locator('[data-open-library]').click();
    const libraryModal = page.getByRole('dialog', { name: 'バイナリ一覧' });
    await expect(libraryModal).toBeVisible();
    await libraryModal.locator('input[type="file"]').setInputFiles({
      name: 'pixel.png',
      mimeType: 'image/png',
      buffer: TINY_PNG,
    });
    await libraryModal.getByRole('button', { name: 'アップロード' }).click();
    await expect(libraryModal.locator('[data-binary-name="pixel.png"]')).toBeVisible();
    await libraryModal.locator('[data-binary-name="pixel.png"]').getByRole('button', { name: '記事に追加' }).click();
    await expect(libraryModal.getByText('に追加済み')).toBeVisible();
    await page.keyboard.press('Escape');

    // Verify file appears in explorer sidebar.
    await expect(page.locator('[data-files]').getByText('pixel.png')).toBeVisible();

    // 7b. Inline create lib.typ (auto-opens in Monaco!), edit it directly, save, rename to helpers/lib.typ, and import in main.typ.
    await page.locator('[data-files]').click({ button: 'right' });
    await page.locator('[data-explorer-context-menu]').getByText('新しいファイル').click();
    const newFileInput = page.getByLabel('新しいファイルのパス');
    await expect(newFileInput).toBeVisible();
    await newFileInput.fill('lib.typ');
    await newFileInput.press('Enter');
    await expect(page.locator('[data-active-file="lib.typ"]')).toBeVisible();
    await expect(page.getByRole('button', { name: '本文に参照を挿入' })).toHaveCount(0);

    await monaco.click();
    await page.keyboard.press('Control+a');
    await page.keyboard.press('Backspace');
    await page.keyboard.insertText('#let greet(x) = [Hello, #x!]');
    await page.getByRole('button', { name: 'ファイルを保存' }).click();
    await expect(page.getByText('ファイルを保存しました。')).toBeVisible();

    // Inline rename lib.typ -> helpers/lib.typ via right-click context menu.
    await page.locator('[data-files]').getByText('lib.typ').click({ button: 'right' });
    await expect(page.locator('[data-explorer-context-menu]').getByText('本文に参照を挿入')).toHaveCount(0);
    await page.locator('[data-explorer-context-menu]').getByText('名前の変更 / 移動 (F2)').click();
    const renameInput = page.getByLabel('ファイル名を変更');
    await expect(renameInput).toBeVisible();
    await renameInput.fill('helpers/lib.typ');
    await renameInput.press('Enter');
    const tree = page.locator('[data-files]');
    const folder = tree.locator('.ide-tree-row').filter({ hasText: 'helpers' });
    const nestedFile = tree.locator('[data-select-file]').filter({ hasText: 'lib.typ' });
    await expect(folder).toBeVisible();
    await expect(nestedFile).toBeVisible();
    const startPadding = (element: Element) => Number.parseFloat(getComputedStyle(element).paddingInlineStart);
    expect(await nestedFile.evaluate(startPadding)).toBeGreaterThan(await folder.evaluate(startPadding));

    // Switch back to main.typ and import greet from helpers/lib.typ.
    await page.getByRole('button', { name: 'main.typ に戻る' }).click();
    await expect(page.locator('[data-active-file="main.typ"]')).toBeVisible();
    await monaco.click();
    await page.keyboard.press('Control+a');
    await page.keyboard.press('Backspace');
    await page.keyboard.insertText('#import "helpers/lib.typ": greet\n= E2E テスト\n\n#greet("World")');
    await expect(previewFrame.locator('body')).toContainText('Hello, World!', { timeout: 10_000 });

    // Edit helpers/lib.typ without saving main.typ or helpers/lib.typ, format with Tinymist typstyle, and verify live preview updates immediately.
    await nestedFile.click();
    await expect(page.locator('[data-active-file="helpers/lib.typ"]')).toBeVisible();
    await monaco.click();
    await page.keyboard.press('Control+a');
    await page.keyboard.press('Backspace');
    await page.keyboard.insertText('#let greet(x)=[Hi, #x!]');
    await page.locator('[data-format-document]').click();
    await expect(page.locator('.monaco-editor .view-lines')).toContainText('#let greet(x) = [Hi, #x!]', {
      timeout: 10_000,
    });
    await expect(previewFrame.locator('body')).toContainText('Hi, World!', { timeout: 10_000 });
    await page.getByRole('button', { name: 'ファイルを保存' }).click();
    await expect(page.getByText('ファイルを保存しました。')).toBeVisible();

    // Verify binary library shows only the latest version of lib.typ (not older saved versions).
    await page.locator('[data-open-library]').click();
    await expect(libraryModal).toBeVisible();
    await expect(libraryModal.locator('[data-binary-name="lib.typ"]')).toHaveCount(1);
    await page.keyboard.press('Escape');

    await page.getByRole('button', { name: 'main.typ に戻る' }).click();
    await expect(page.locator('[data-active-file="main.typ"]')).toBeVisible();
    await monaco.click();

    await page.route('**/embeds/youtube/jHdMsJ5L-s4', (route) => route.fulfill({ json: { width: 180, height: 320 } }));
    // The external frames are requested immediately and can run their own scripts inside the preview.
    for (const [url, label] of [
      ['https://www.youtube-nocookie.com/embed/**', 'YouTube player loaded'],
      ['https://platform.twitter.com/embed/**', 'X widget loaded'],
      ['https://embed.nicovideo.jp/watch/**', 'Nico player loaded'],
      ['https://example.com/embedded', 'Embedded page loaded'],
    ] as const) {
      await page.route(url, (route) =>
        route.fulfill({
          contentType: 'text/html',
          body: `<body><script>
            document.body.textContent = ${JSON.stringify(label)};
            parent.postMessage({ 'twttr.embed': { method: 'twttr.private.resize', params: [{ height: '143.5' }] } }, '*');
          </script>`,
        })
      );
    }
    await page.keyboard.press('End');
    await page.keyboard.insertText(
      '\n\n$x^2 / y$\n\n$ sum_(i=1)^n i = (n(n+1))/2 $\n\n#youtube("https://youtu.be/jHdMsJ5L-s4")\n\n#tweet("https://x.com/example/status/12345")\n\n#niconico("https://nico.ms/sm123")\n\n#iframe("https://example.com/embedded")'
    );
    await expect(previewFrame.frameLocator('iframe[title="YouTube 動画"]').locator('body')).toHaveText(
      'YouTube player loaded'
    );
    await expect(previewFrame.locator('math:not([display]) mfrac')).toBeVisible();
    await expect(previewFrame.locator('math[display="block"] mfrac')).toBeVisible();
    const youtubeFrame = previewFrame.locator('iframe[title="YouTube 動画"]');
    await expect(youtubeFrame).toHaveCSS('aspect-ratio', '180 / 320');
    const youtubeBox = await youtubeFrame.boundingBox();
    if (!youtubeBox) throw new Error('YouTube frame is not visible');
    expect(youtubeBox.width / youtubeBox.height).toBeCloseTo(9 / 16, 2);
    await expect(previewFrame.locator('.blog-embed-youtube figcaption')).toHaveCSS('text-align', 'start');
    await expect(previewFrame.getByRole('link', { name: 'YouTubeで開く' })).toBeVisible();

    await expect(previewFrame.frameLocator('iframe[title="X の投稿"]').locator('body')).toHaveText('X widget loaded');
    await expect(previewFrame.locator('iframe[title="X の投稿"]')).toHaveCSS('height', '148px');
    await expect(previewFrame.getByRole('link', { name: 'Twitterで開く' })).toBeVisible();
    await expect(previewFrame.locator('.blog-embed-tweet figcaption')).toHaveCSS('text-align', 'start');

    await expect(previewFrame.frameLocator('iframe[title="ニコニコ動画"]').locator('body')).toHaveText(
      'Nico player loaded'
    );
    const genericFrame = previewFrame.locator('iframe[title="埋め込みページ"]');
    await expect(genericFrame).toHaveAttribute('sandbox', 'allow-scripts');
    await expect(previewFrame.frameLocator('iframe[title="埋め込みページ"]').locator('body')).toHaveText(
      'Embedded page loaded'
    );

    // 7c. Verify preview scroll position is preserved across edits.
    const previewIframe = page.locator('iframe[title="記事のプレビュー"]');
    const scrolledY = await previewIframe.evaluate((el: HTMLIFrameElement) => {
      const win = el.contentWindow;
      if (!win) return 0;
      win.scrollTo(0, 300);
      return win.scrollY;
    });
    expect(scrolledY).toBeGreaterThan(100);
    await monaco.click();
    await page.keyboard.press('Control+End');
    await page.keyboard.insertText('\n\nScroll check paragraph');
    await expect(previewFrame.locator('body')).toContainText('Scroll check paragraph', { timeout: 10_000 });
    await expect
      .poll(() => previewIframe.evaluate((el: HTMLIFrameElement) => el.contentWindow?.scrollY ?? 0))
      .toBeGreaterThan(100);

    // 8. Publish article via Mantine confirm dialog and verify status badge.
    await page.getByRole('button', { name: '公開' }).click();
    const confirmDialog = page.getByRole('dialog', { name: '記事を公開' });
    await expect(confirmDialog).toBeVisible();
    await confirmDialog.getByRole('button', { name: '公開する' }).click();
    await expect(page.locator('[data-publication-state]')).toHaveText('公開済み', { timeout: 15_000 });
  });
});
