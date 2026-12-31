'use client';

import { Alert, Group, Loader, Text } from '@mantine/core';
import Eye from 'lucide-react/icons/eye';
import { type JSX, useEffect, useRef } from 'react';
import { useEditor } from './EditorContext';

export function PreviewPane(): JSX.Element {
  const { preview, previewStatus } = useEditor();
  const iframeRef = useRef<HTMLIFrameElement>(null);
  const scrollPosRef = useRef({ x: 0, y: 0 });
  const detachScrollRef = useRef<(() => void) | null>(null);

  useEffect(
    () => () => {
      detachScrollRef.current?.();
      detachScrollRef.current = null;
    },
    []
  );

  function handleLoad(): void {
    detachScrollRef.current?.();
    detachScrollRef.current = null;
    const win = iframeRef.current?.contentWindow;
    if (!win) return;

    const { x, y } = scrollPosRef.current;
    const restore = (): void => {
      if (x !== 0 || y !== 0) {
        win.scrollTo(x, y);
      }
    };
    restore();

    const frameId = win.requestAnimationFrame(() => {
      restore();
      const onScroll = (): void => {
        scrollPosRef.current = { x: win.scrollX, y: win.scrollY };
      };
      win.addEventListener('scroll', onScroll, { passive: true });
      detachScrollRef.current = () => {
        win.removeEventListener('scroll', onScroll);
      };
    });
    detachScrollRef.current = () => {
      win.cancelAnimationFrame(frameId);
    };
  }

  return (
    <section className="ide-preview-pane">
      <Group justify="space-between" px="sm" h={36} className="ide-pane-header">
        <Group gap={6}>
          <Eye size={14} />
          <Text size="xs" fw={600}>
            プレビュー
          </Text>
        </Group>
        {previewStatus === '更新中…' && (
          <Group gap={6} data-preview-status role="status">
            <Loader size={12} />
            <Text size="xs" c="dimmed">
              更新中…
            </Text>
          </Group>
        )}
      </Group>
      {previewStatus && previewStatus !== '更新中…' && (
        <Alert color="red" variant="light" radius={0} py="xs" data-preview-status role="status">
          <Text size="xs" ff="monospace" style={{ whiteSpace: 'pre-wrap' }}>
            {previewStatus}
          </Text>
        </Alert>
      )}
      <iframe
        ref={iframeRef}
        title="記事のプレビュー"
        sandbox="allow-same-origin allow-scripts allow-popups allow-popups-to-escape-sandbox allow-presentation"
        srcDoc={preview}
        onLoad={handleLoad}
      />
    </section>
  );
}
