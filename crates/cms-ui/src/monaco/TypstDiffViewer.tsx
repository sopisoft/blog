'use client';

import { Box, Skeleton, useComputedColorScheme } from '@mantine/core';
import type * as Monaco from 'monaco-editor';
import { type JSX, useEffect, useRef, useState } from 'react';
import { loadMonaco } from './loader';

export function TypstDiffViewer({
  original,
  modified,
  sideBySide = true,
}: {
  original: string;
  modified: string;
  sideBySide?: boolean;
}): JSX.Element {
  const containerRef = useRef<HTMLDivElement>(null);
  const diffRef = useRef<Monaco.editor.IStandaloneDiffEditor | null>(null);
  const monacoRef = useRef<typeof Monaco | null>(null);
  const [loaded, setLoaded] = useState(false);
  const colorScheme = useComputedColorScheme('light', { getInitialValueInEffect: true });

  useEffect(() => {
    let active = true;
    let editor: Monaco.editor.IStandaloneDiffEditor | null = null;

    async function mountDiff(): Promise<void> {
      const monaco = await loadMonaco();
      if (!active || !containerRef.current) return;
      monacoRef.current = monaco;
      editor = monaco.editor.createDiffEditor(containerRef.current, {
        readOnly: true,
        renderSideBySide: true,
        automaticLayout: true,
        minimap: { enabled: false },
        wordWrap: 'on',
        fontSize: 13,
        scrollBeyondLastLine: false,
      });
      diffRef.current = editor;
      setLoaded(true);
    }

    void mountDiff();

    return () => {
      active = false;
      const model = editor?.getModel();
      editor?.dispose();
      model?.original.dispose();
      model?.modified.dispose();
      diffRef.current = null;
    };
  }, []);

  useEffect(() => {
    if (!loaded || !monacoRef.current || !diffRef.current) return;
    const monaco = monacoRef.current;
    const prev = diffRef.current.getModel();
    const originalModel = monaco.editor.createModel(original, 'typst');
    const modifiedModel = monaco.editor.createModel(modified, 'typst');
    diffRef.current.setModel({ original: originalModel, modified: modifiedModel });
    prev?.original.dispose();
    prev?.modified.dispose();
  }, [loaded, original, modified]);

  useEffect(() => {
    if (!loaded) return;
    monacoRef.current?.editor.setTheme(colorScheme === 'dark' ? 'vs-dark' : 'vs');
  }, [loaded, colorScheme]);

  useEffect(() => {
    if (!loaded) return;
    diffRef.current?.updateOptions({ renderSideBySide: sideBySide });
  }, [loaded, sideBySide]);

  return (
    <Box
      pos="relative"
      h={480}
      style={{
        border: '1px solid var(--mantine-color-default-border)',
        borderRadius: 'var(--mantine-radius-md)',
        overflow: 'hidden',
      }}
      data-history-diff
    >
      {!loaded && <Skeleton h="100%" radius={0} />}
      <div ref={containerRef} style={{ width: '100%', height: '100%', display: loaded ? 'block' : 'none' }} />
    </Box>
  );
}
