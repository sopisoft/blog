import { type ReactNode, useDeferredValue, useEffect, useState } from 'react';
import { isSessionExpired, JSON_HEADERS, SessionEnded } from './helpers';

export function useLivePreview({
  base,
  busy,
  revision,
  title,
  source,
  draftFiles,
  initialPreview,
}: {
  base: string;
  busy: boolean;
  revision: string;
  title: string;
  source: string;
  draftFiles: Record<string, string>;
  initialPreview: string | null;
}): {
  preview: string;
  setPreview: (html: string) => void;
  previewStatus: ReactNode;
} {
  const [preview, setPreview] = useState(initialPreview ?? '');
  const [previewStatus, setPreviewStatus] = useState<ReactNode>();
  const deferredSource = useDeferredValue(source);
  const deferredTitle = useDeferredValue(title);
  const serializedFiles = Object.keys(draftFiles).length > 0 ? JSON.stringify(draftFiles) : '';
  const deferredFiles = useDeferredValue(serializedFiles);

  useEffect(() => {
    if (busy) return;
    const controller = new AbortController();
    let timer = window.setTimeout(() => {
      void refresh();
    }, 350);

    async function refresh(): Promise<void> {
      setPreviewStatus('更新中…');
      try {
        const body = new URLSearchParams({
          revision,
          title: deferredTitle,
          source: deferredSource,
          action: 'preview',
        });
        if (deferredFiles) body.set('files', deferredFiles);
        const response = await fetch(`${base}/preview`, {
          method: 'POST',
          headers: JSON_HEADERS,
          signal: controller.signal,
          body,
        });
        if (controller.signal.aborted) return;
        if (response.status === 429) {
          timer = window.setTimeout(() => {
            void refresh();
          }, 750);
          return;
        }
        if (isSessionExpired(response)) {
          setPreviewStatus(<SessionEnded />);
          return;
        }
        if (!response.ok) {
          setPreviewStatus(
            response.status === 409
              ? '別のタブで下書きが更新されました。入力は編集欄に残っています。'
              : 'プレビューを更新できませんでした。'
          );
          return;
        }
        const result = (await response.json()) as { html?: string; error?: string };
        if (controller.signal.aborted) return;
        if (result.html !== undefined) setPreview(result.html);
        setPreviewStatus(result.error ?? '');
      } catch {
        if (!controller.signal.aborted) setPreviewStatus('プレビューとの通信に失敗しました。');
      }
    }

    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [base, busy, deferredFiles, deferredSource, deferredTitle, revision]);

  return { preview, setPreview, previewStatus };
}
