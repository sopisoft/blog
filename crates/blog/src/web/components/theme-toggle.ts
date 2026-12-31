type ThemeMode = 'system' | 'light' | 'dark';

const COOKIE_NAME = 'theme';
const ONE_YEAR_SECONDS = 60 * 60 * 24 * 365;

const ORDER: readonly ThemeMode[] = ['system', 'light', 'dark'];

const META: Record<ThemeMode, { label: string; hint: string; icon: string }> = {
  system: {
    label: '自動',
    hint: 'テーマ（クリックでライトに切替）',
    icon: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M12 3a9 9 0 0 0 0 18z" fill="currentColor"/></svg>',
  },
  light: {
    label: 'ライト',
    hint: 'テーマ（クリックでダークに切替）',
    icon: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"/></svg>',
  },
  dark: {
    label: 'ダーク',
    hint: 'テーマ（クリックで自動に切替）',
    icon: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>',
  },
};

function parseTheme(value: string | null | undefined): ThemeMode {
  if (value === 'light' || value === 'dark') return value;
  return 'system';
}

function readThemeCookie(): ThemeMode {
  for (const pair of document.cookie.split(';')) {
    const [key, value] = pair.trim().split('=');
    if (key === COOKIE_NAME) return parseTheme(value);
  }
  return 'system';
}

function nextTheme(current: ThemeMode): ThemeMode {
  return ORDER[(ORDER.indexOf(current) + 1) % ORDER.length];
}

function persistThemeCookie(theme: ThemeMode): void {
  const secure = location.protocol === 'https:' ? '; Secure' : '';
  if (theme === 'system') {
    document.cookie = `${COOKIE_NAME}=; Path=/; Max-Age=0; SameSite=Lax${secure}`;
  } else {
    document.cookie = `${COOKIE_NAME}=${theme}; Path=/; Max-Age=${ONE_YEAR_SECONDS}; SameSite=Lax${secure}`;
  }
}

function applyTheme(theme: ThemeMode): void {
  if (theme === 'system') {
    document.documentElement.removeAttribute('data-theme');
  } else {
    document.documentElement.setAttribute('data-theme', theme);
  }
  window.dispatchEvent(new CustomEvent('blog-theme-change', { detail: { theme } }));
}

export class BlogThemeToggle extends HTMLElement {
  private abort: AbortController | null = null;

  connectedCallback(): void {
    this.abort?.abort();
    this.abort = new AbortController();
    const { signal } = this.abort;

    const syncFromCookie = (): void => {
      const theme = readThemeCookie();
      const current = parseTheme(document.documentElement.getAttribute('data-theme'));
      if (theme !== current) {
        applyTheme(theme);
      }
      this.render(theme);
    };

    syncFromCookie();
    window.addEventListener('pageshow', syncFromCookie, { signal });

    this.addEventListener(
      'click',
      () => {
        const current = parseTheme(document.documentElement.getAttribute('data-theme'));
        const next = nextTheme(current);
        applyTheme(next);
        persistThemeCookie(next);
        this.render(next);
      },
      { signal }
    );
  }

  disconnectedCallback(): void {
    this.abort?.abort();
    this.abort = null;
  }

  private render(theme: ThemeMode): void {
    const button = this.querySelector<HTMLButtonElement>('button');
    if (!button) return;
    const meta = META[theme];
    button.dataset.theme = theme;
    button.title = `${meta.label}${meta.hint}`;
    button.innerHTML = `${meta.icon}<span>${meta.label}</span><span class="sr-only">${meta.hint}</span>`;
  }
}
