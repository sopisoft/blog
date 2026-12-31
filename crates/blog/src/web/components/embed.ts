type TwitterEmbedMessage = {
  'twttr.embed'?: {
    method?: string;
    params?: { height?: string | number }[];
  };
};

function effectiveTheme(): 'light' | 'dark' {
  const attr = document.documentElement.getAttribute('data-theme');
  if (attr === 'light' || attr === 'dark') return attr;
  return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

function replaceTweetTheme(frame: HTMLIFrameElement): HTMLIFrameElement {
  try {
    const url = new URL(frame.src);
    if (url.origin !== 'https://platform.twitter.com') return frame;
    const theme = effectiveTheme();
    if (url.searchParams.get('theme') === theme) return frame;
    url.searchParams.set('theme', theme);
    // Replace the iframe element so theme changes never push to session history.
    const next = frame.cloneNode(false) as HTMLIFrameElement;
    next.src = url.toString();
    frame.replaceWith(next);
    return next;
  } catch {
    return frame;
  }
}

function embedApiOrigin(): string {
  if (location.origin && location.origin !== 'null') return location.origin;
  try {
    const parentOrigin = window.parent?.location.origin;
    if (parentOrigin && parentOrigin !== 'null') return parentOrigin;
  } catch {
    // Cross-origin parent cannot be inspected.
  }
  return '';
}

async function applyYouTubeDimensions(frame: HTMLIFrameElement, signal: AbortSignal): Promise<void> {
  const id = new URL(frame.src).pathname.split('/').pop();
  if (!/^[\w-]{11}$/.test(id ?? '')) return;
  try {
    const response = await fetch(`${embedApiOrigin()}/embeds/youtube/${id}`, { signal });
    if (!response.ok) return;
    const { width, height } = (await response.json()) as { width?: number; height?: number };
    if (
      typeof width === 'number' &&
      typeof height === 'number' &&
      Number.isInteger(width) &&
      width > 0 &&
      Number.isInteger(height) &&
      height > 0
    ) {
      frame.style.aspectRatio = `${width} / ${height}`;
    }
  } catch {
    // Keep the CSS aspect ratio if the metadata is unavailable or aborted.
  }
}

export class BlogEmbed extends HTMLElement {
  private abort: AbortController | null = null;
  private frame: HTMLIFrameElement | null = null;

  connectedCallback(): void {
    this.abort?.abort();
    this.abort = new AbortController();
    const { signal } = this.abort;

    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', () => this.init(signal), { once: true, signal });
    } else {
      this.init(signal);
    }
  }

  private init(signal: AbortSignal): void {
    this.frame = this.querySelector<HTMLIFrameElement>('iframe');
    if (!this.frame) return;

    const provider = this.getAttribute('provider');
    if (provider === 'youtube') {
      void applyYouTubeDimensions(this.frame, signal);
    } else if (provider === 'tweet') {
      this.frame = replaceTweetTheme(this.frame);
      const onThemeChange = (): void => {
        if (this.frame) this.frame = replaceTweetTheme(this.frame);
      };
      window.addEventListener('blog-theme-change', onThemeChange, { signal });
      window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', onThemeChange, { signal });
      window.addEventListener(
        'message',
        (event: MessageEvent<TwitterEmbedMessage | undefined>) => {
          const frame = this.frame;
          if (!frame || event.origin !== 'https://platform.twitter.com') return;
          if (frame.contentWindow !== event.source) return;
          const message = event.data?.['twttr.embed'];
          const unavailable = message?.method === 'twttr.private.no_results';
          if (!unavailable && message?.method !== 'twttr.private.resize') return;
          const reportedHeight = message.params?.[0]?.height;
          const height = typeof reportedHeight === 'string' ? Number(reportedHeight) : reportedHeight;
          if (
            !unavailable &&
            (typeof height !== 'number' || !Number.isFinite(height) || height < 1 || height > 10000)
          ) {
            return;
          }
          if (unavailable) {
            frame.hidden = true;
          } else if (!frame.hidden && typeof height === 'number') {
            frame.style.height = `${Math.ceil(height) + 4}px`;
          }
        },
        { signal }
      );
    }
  }

  disconnectedCallback(): void {
    this.abort?.abort();
    this.abort = null;
    this.frame = null;
  }
}

export function registerBlogEmbed(): void {
  if (!customElements.get('blog-embed')) {
    customElements.define('blog-embed', BlogEmbed);
  }
}
