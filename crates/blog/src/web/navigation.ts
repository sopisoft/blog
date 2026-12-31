import { registerComponents } from './components';

registerComponents();

type HistoryMode = 'push' | 'replace' | 'none';

async function navigate(url: URL, historyMode: HistoryMode): Promise<void> {
  try {
    const response = await fetch(url.href, { headers: { Accept: 'text/html' } });
    if (!response.ok || !response.headers.get('content-type')?.includes('text/html')) {
      location.assign(url.href);
      return;
    }
    const html = await response.text();
    const doc = new DOMParser().parseFromString(html, 'text/html');
    const nextMain = doc.querySelector('main');
    const currentMain = document.querySelector('main');
    if (!nextMain || !currentMain) {
      location.assign(url.href);
      return;
    }

    const update = (): void => {
      document.title = doc.title;
      currentMain.replaceWith(nextMain);
      if (historyMode === 'push') {
        history.pushState(null, '', url.href);
        window.scrollTo(0, 0);
      } else if (historyMode === 'replace') {
        history.replaceState(null, '', url.href);
      }
    };

    if (document.visibilityState === 'visible' && typeof document.startViewTransition === 'function') {
      const transition = document.startViewTransition(update);
      void transition.ready.catch(() => {});
      void transition.finished.catch(() => {});
    } else {
      update();
    }
  } catch {
    location.assign(url.href);
  }
}

document.addEventListener('click', (event: MouseEvent) => {
  if (
    event.defaultPrevented ||
    event.button !== 0 ||
    event.metaKey ||
    event.ctrlKey ||
    event.shiftKey ||
    event.altKey
  ) {
    return;
  }
  const target = event.target instanceof Element ? event.target.closest<HTMLAnchorElement>('a[href]') : null;
  if (!target || target.target === '_blank' || target.hasAttribute('download')) return;
  const url = new URL(target.href, location.href);
  if (url.origin !== location.origin) return;
  if (url.pathname.startsWith('/media/') || url.pathname.startsWith('/assets/')) return;
  if (url.pathname === location.pathname && url.search === location.search && url.hash) return;
  event.preventDefault();
  void navigate(url, target.dataset.history === 'replace' ? 'replace' : 'push');
});

document.addEventListener('submit', (event: SubmitEvent) => {
  if (event.defaultPrevented || !(event.target instanceof HTMLFormElement)) return;
  const form = event.target;
  if (form.method.toLowerCase() !== 'get') return;
  const url = new URL(form.action || location.href, location.href);
  if (url.origin !== location.origin) return;
  url.search = '';
  for (const [key, value] of new FormData(form)) {
    if (typeof value === 'string') {
      const trimmed = value.trim();
      if (trimmed) url.searchParams.set(key, trimmed);
    }
  }
  event.preventDefault();
  void navigate(url, 'push');
});

window.addEventListener('popstate', () => {
  void navigate(new URL(location.href), 'none');
});
