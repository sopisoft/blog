import { type ChildProcess, spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

const ROOT = resolve(import.meta.dirname, '../..');
const BLOG_PORT = 13103;
const ORIGIN = `http://127.0.0.1:${BLOG_PORT}`;
const AXE_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];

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

function seedBlogDatabase(dbPath: string): void {
  const db = new DatabaseSync(dbPath);
  db.exec(`
    INSERT INTO posts (slug, title, body, published_at) VALUES
      ('rust-vec', 'Rust と SQLite vec1', 'Rust から SQLite の vec1 仮想テーブルを使ってベクトル検索する。', '2026-12-30T00:00:00Z'),
      ('pasta', 'ペペロンチーノの作り方', 'にんにくと唐辛子をオリーブオイルで炒めてパスタを和える。', '2026-12-29T00:00:00Z'),
      ('quick-tip', 'SQLite WAL の小ネタ', 'WAL モードにすると読み書きの並行性が上がる。', '2026-12-30T12:00:00Z');
    INSERT INTO cms_articles (slug, html) VALUES
      ('rust-vec', '<h2>概要</h2><p>Rust から <code>vec1</code> 仮想テーブルを使って検索します。</p><blockquote><p>高速なコサイン距離検索が可能です。</p></blockquote>');
    INSERT INTO cms_post_tags (slug, tag) VALUES
      ('rust-vec', 'Rust'),
      ('rust-vec', 'SQLite'),
      ('rust-vec', 'DB'),
      ('rust-vec', 'Search'),
      ('rust-vec', 'Extra'),
      ('quick-tip', 'short'),
      ('quick-tip', 'SQLite');
  `);
  db.close();
}

async function expectNoViolations(page: Page, label: string): Promise<void> {
  const results = await new AxeBuilder({ page }).withTags(AXE_TAGS).analyze();
  expect(results.violations, `${label} has accessibility violations`).toEqual([]);
}

async function setTheme(page: Page, mode: 'light' | 'dark'): Promise<void> {
  await page.context().addCookies([{ name: 'theme', value: mode, url: ORIGIN }]);
  await page.reload({ waitUntil: 'networkidle' });
  await expect(page.locator('html')).toHaveAttribute('data-theme', mode);
}

test.describe('Blog accessibility (axe-core WCAG 2.2 AA)', () => {
  let workdir = '';
  let blogProc: ChildProcess | null = null;

  test.beforeAll(async () => {
    workdir = mkdtempSync(join(tmpdir(), 'blog-a11y-e2e-'));
    const dbPath = join(workdir, 'blog.sqlite3');
    const targetDir = process.env.CARGO_TARGET_DIR ? resolve(ROOT, process.env.CARGO_TARGET_DIR) : join(ROOT, 'target');
    const binary = join(targetDir, 'debug/blog');

    blogProc = spawn(binary, [], {
      cwd: ROOT,
      env: {
        ...process.env,
        IP: '127.0.0.1',
        PORT: String(BLOG_PORT),
        PUBLIC_ORIGIN: ORIGIN,
        DATABASE_PATH: dbPath,
        GEMINI_API_KEY: '',
      },
      stdio: ['ignore', 'pipe', 'pipe'],
    });

    await waitForPort(`${ORIGIN}/`);
    seedBlogDatabase(dbPath);
  });

  test.afterAll(async () => {
    blogProc?.kill('SIGTERM');
    if (workdir) rmSync(workdir, { recursive: true, force: true });
  });

  for (const mode of ['light', 'dark'] as const) {
    test(`index, advanced search, date picker, and article pass WCAG 2.2 AA in ${mode} mode`, async ({ page }) => {
      await page.goto(`${ORIGIN}/`, { waitUntil: 'networkidle' });
      await setTheme(page, mode);
      await expectNoViolations(page, `index (${mode})`);

      // Verify WCAG 2.2 2.5.8 target size (>= 24px height) on buttons and tag chips.
      for (const selector of ['blog-theme-toggle button', '.post-tags .chip']) {
        const box = await page.locator(selector).first().boundingBox();
        expect(box?.height ?? 0, `${selector} height must be >= 24px`).toBeGreaterThanOrEqual(24);
      }

      // Open advanced search and add a tag chip.
      await page.locator('.search-filters summary').click();
      await page.locator('#qb-tag-all').fill('Rust');
      await page.locator('[data-qb-add-tag="all"]').click();
      await expect(page.locator('.qb-chip')).toHaveText('#Rust ×');
      await expectNoViolations(page, `advanced search (${mode})`);

      // Open custom date picker dialog and verify keyboard navigation + a11y.
      await page.locator('.dp-toggle').first().click();
      const dialog = page.locator('.dp-popover[role="dialog"]');
      await expect(dialog).toBeVisible();
      await expectNoViolations(page, `date picker dialog (${mode})`);
      await page.keyboard.press('ArrowRight');
      await page.keyboard.press('Escape');
      await expect(dialog).toHaveCount(0);

      // Switch to Shorts tab and audit shorts feed + short article breadcrumb.
      await page.locator('.feed-tab', { hasText: 'ショート' }).click();
      await expect(page).toHaveURL(/\/shorts$/);
      await expect(page.locator('.post-item')).toHaveCount(1);
      await expect(page.locator('.post-title').first()).toHaveText('SQLite WAL の小ネタ');
      await expectNoViolations(page, `shorts (${mode})`);

      await page.locator('.post-item').first().click();
      await expect(page).toHaveURL(/\/posts\/quick(-|%2D)tip$/);
      await expect(page.locator('.breadcrumb a')).toHaveAttribute('href', '/shorts');
      await expect(page.locator('.breadcrumb [aria-current="page"]')).toHaveText('SQLite WAL の小ネタ');
      await expectNoViolations(page, `short article (${mode})`);

      // Navigate back to Articles and audit normal article page + breadcrumb.
      await page.goto(`${ORIGIN}/`, { waitUntil: 'networkidle' });
      await page.locator('.post-item').first().click();
      await expect(page).toHaveURL(/\/posts\/rust(-|%2D)vec$/);
      await expect(page.locator('.breadcrumb [aria-current="page"]')).toHaveText('Rust と SQLite vec1');
      await expectNoViolations(page, `article (${mode})`);
    });
  }

  test('serves rss.xml, sitemap.xml, llms.txt, and markdown posts', async ({ request }) => {
    const rss = await request.get(`${ORIGIN}/rss.xml`);
    expect(rss.status()).toBe(200);
    expect(rss.headers()['content-type']).toContain('application/xml');
    expect(rss.headers()['access-control-allow-origin']).toBe('*');
    expect(rss.headers()['content-security-policy']).toContain("default-src 'none'");
    const rssBody = await rss.text();
    expect(rssBody).toContain('<title>Rust と SQLite vec1</title>');
    expect(rssBody).toContain(`${ORIGIN}/rss.xml`);

    const sitemap = await request.get(`${ORIGIN}/sitemap.xml`);
    expect(sitemap.status()).toBe(200);
    expect(await sitemap.text()).toContain(`${ORIGIN}/shorts`);

    const llms = await request.get(`${ORIGIN}/llms.txt`);
    expect(llms.status()).toBe(200);
    const llmsBody = await llms.text();
    expect(llmsBody).toContain('## Articles');
    expect(llmsBody).toContain('## Shorts');
    expect(llmsBody).toContain('.md');

    const md = await request.get(`${ORIGIN}/posts/rust-vec.md`);
    expect(md.status()).toBe(200);
    expect(md.headers()['content-type']).toContain('text/markdown');
    expect(await md.text()).toContain('# Rust と SQLite vec1');

    const full = await request.get(`${ORIGIN}/llms-full.txt`);
    expect(full.status()).toBe(404);

    const articleRes = await request.get(`${ORIGIN}/posts/rust-vec`);
    expect(articleRes.headers()['access-control-allow-origin']).toBeUndefined();
    expect(articleRes.headers()['content-security-policy']).toContain("script-src 'self'");
    const articleHtml = await articleRes.text();
    expect(articleHtml).toContain('property="og:type" content="article"');
    expect(articleHtml).toContain('property="og:title" content="Rust と SQLite vec1"');
    expect(articleHtml).toContain(`${ORIGIN}/og/rust%2Dvec.png`);
    expect(articleHtml).toContain('name="twitter:card" content="summary_large_image"');
    expect(articleHtml).not.toContain('noindex');

    const searchHtml = await (await request.get(`${ORIGIN}/?q=Rust`)).text();
    expect(searchHtml).toContain('name="robots" content="noindex, follow"');
  });
});
