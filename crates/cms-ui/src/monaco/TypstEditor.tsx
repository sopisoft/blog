'use client';

import { Box, Skeleton, useComputedColorScheme } from '@mantine/core';
import type * as Monaco from 'monaco-editor';
import { type JSX, type Ref, useEffect, useEffectEvent, useImperativeHandle, useRef, useState } from 'react';
import { type LspStatus, TypstLspClient } from '../lsp/client';
import { ROOT_URI } from '../lsp/types';
import type { ArticleRef } from '../types';
import { loadMonaco } from './loader';
import { registerPostCompletionProvider } from './postCompletion';

export type TypstEditorHandle = {
  focus: () => void;
  insert: (text: string) => void;
  format: () => void;
};

function languageForPath(filePath: string): string {
  if (filePath.endsWith('.typ')) return 'typst';
  if (filePath.endsWith('.json')) return 'json';
  if (filePath.endsWith('.css')) return 'css';
  if (filePath.endsWith('.md')) return 'markdown';
  return 'plaintext';
}

export function TypstEditor({
  ref,
  filePath,
  value,
  onChange,
  onSave,
  lspPath,
  lspKey,
  articles,
  readOnly = false,
  onLspStatus,
}: {
  ref?: Ref<TypstEditorHandle>;
  filePath: string;
  value: string;
  onChange: (value: string) => void;
  onSave: () => void;
  lspPath: string;
  lspKey: string;
  articles: ArticleRef[];
  readOnly?: boolean;
  onLspStatus?: (status: LspStatus) => void;
}): JSX.Element {
  const containerRef = useRef<HTMLDivElement>(null);
  const editorRef = useRef<Monaco.editor.IStandaloneCodeEditor | null>(null);
  const monacoRef = useRef<typeof Monaco | null>(null);
  const lspRef = useRef<TypstLspClient | null>(null);
  const contentSubRef = useRef<Monaco.IDisposable | null>(null);
  const [loaded, setLoaded] = useState(false);
  const colorScheme = useComputedColorScheme('light', { getInitialValueInEffect: true });

  const getArticles = useEffectEvent(() => articles);

  const handleContentChange = useEffectEvent((next: string) => {
    onChange(next);
  });
  const handleSave = useEffectEvent(() => {
    onSave();
  });
  const handleLspStatus = useEffectEvent((status: LspStatus) => {
    onLspStatus?.(status);
  });

  const attachModel = useEffectEvent(
    (monaco: typeof Monaco, editor: Monaco.editor.IStandaloneCodeEditor, path: string) => {
      contentSubRef.current?.dispose();
      const uri = monaco.Uri.parse(`${ROOT_URI}/${path}`);
      const lang = languageForPath(path);
      const existing = monaco.editor.getModel(uri);
      const model = existing ?? monaco.editor.createModel(value, lang, uri);
      if (existing && existing.getValue() !== value) {
        existing.setValue(value);
      }
      if (editor.getModel() !== model) {
        editor.setModel(model);
      }
      lspRef.current?.syncDocument(uri.toString(), model.getValue());
      contentSubRef.current = model.onDidChangeContent(() => {
        const next = model.getValue();
        handleContentChange(next);
        lspRef.current?.syncDocument(uri.toString(), next);
      });
    }
  );

  useImperativeHandle(ref, () => ({
    focus() {
      editorRef.current?.focus();
    },
    insert(text: string) {
      const editor = editorRef.current;
      const monaco = monacoRef.current;
      if (!editor || !monaco) return;
      const selection = editor.getSelection() ?? new monaco.Selection(1, 1, 1, 1);
      editor.executeEdits('cms-insert', [{ range: selection, text, forceMoveMarkers: true }]);
      editor.focus();
    },
    format() {
      void editorRef.current?.getAction('editor.action.formatDocument')?.run();
    },
  }));

  useEffect(() => {
    let active = true;
    let editor: Monaco.editor.IStandaloneCodeEditor | null = null;

    async function mountEditor(): Promise<void> {
      const monaco = await loadMonaco();
      if (!active || !containerRef.current) return;
      monacoRef.current = monaco;

      editor = monaco.editor.create(containerRef.current, {
        theme: 'vs',
        automaticLayout: true,
        minimap: { enabled: false },
        wordWrap: 'on',
        fontSize: 14,
        lineNumbers: 'on',
        scrollBeyondLastLine: false,
        tabSize: 2,
        padding: { top: 10, bottom: 10 },
        quickSuggestions: { other: true, comments: false, strings: true },
        ariaLabel: 'Typst 原稿',
      });
      editorRef.current = editor;

      editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => {
        handleSave();
      });

      setLoaded(true);
    }

    void mountEditor();

    return () => {
      active = false;
      contentSubRef.current?.dispose();
      contentSubRef.current = null;
      lspRef.current?.dispose();
      lspRef.current = null;
      editor?.dispose();
      editorRef.current = null;
      if (monacoRef.current) {
        for (const model of monacoRef.current.editor.getModels()) {
          if (model.uri.toString().startsWith(`${ROOT_URI}/`)) {
            model.dispose();
          }
        }
      }
    };
  }, []);

  useEffect(() => {
    if (!loaded || !monacoRef.current || !editorRef.current) return;
    attachModel(monacoRef.current, editorRef.current, filePath);
  }, [loaded, filePath]);

  useEffect(() => {
    if (!loaded || !monacoRef.current) return;
    const disposable = registerPostCompletionProvider(monacoRef.current, () => getArticles());
    return () => {
      disposable.dispose();
    };
  }, [loaded]);

  useEffect(() => {
    if (!loaded || !monacoRef.current) return;
    const protocol = location.protocol === 'https:' ? 'wss:' : 'ws:';
    const wsUrl = `${protocol}//${location.host}${lspPath}`;
    const client = new TypstLspClient(
      monacoRef.current,
      () => editorRef.current?.getModel() ?? null,
      wsUrl,
      (status) => {
        handleLspStatus(status);
      }
    );
    lspRef.current = client;
    return () => {
      client.dispose();
      if (lspRef.current === client) lspRef.current = null;
    };
  }, [loaded, lspPath, lspKey]);

  useEffect(() => {
    if (!loaded) return;
    monacoRef.current?.editor.setTheme(colorScheme === 'dark' ? 'vs-dark' : 'vs');
  }, [loaded, colorScheme]);

  useEffect(() => {
    if (!loaded) return;
    editorRef.current?.updateOptions({ readOnly });
  }, [loaded, readOnly]);

  useEffect(() => {
    const model = editorRef.current?.getModel();
    if (model && model.getValue() !== value) {
      model.setValue(value);
    }
  }, [value]);

  return (
    <Box pos="relative" style={{ flex: 1, minHeight: 0, height: '100%', overflow: 'hidden' }}>
      {!loaded && <Skeleton h="100%" mih={320} radius={0} />}
      <div ref={containerRef} style={{ width: '100%', height: '100%', display: loaded ? 'block' : 'none' }} />
    </Box>
  );
}
