'use client';

import {
  type Dispatch,
  type ReactNode,
  type RefObject,
  type SetStateAction,
  useCallback,
  useMemo,
  useState,
} from 'react';
import { isEditableTextFile } from '../files/tree-data';
import type { TypstEditorHandle } from '../monaco/TypstEditor';
import type { Binary } from '../types';

export const BUILTIN_FILE: Binary = {
  id: 'builtin.typ',
  name: 'builtin.typ',
  path: 'builtin.typ',
  suggestedPath: 'builtin.typ',
  mime: 'text/plain',
};

export function useOpenFiles({
  media,
  source,
  setSource,
  setSelected,
  setFeedback,
  setLayout,
  editorRef,
}: {
  media: Binary[];
  source: string;
  setSource: (value: string) => void;
  setSelected: (id: string | null) => void;
  setFeedback: (node: ReactNode) => void;
  setLayout: Dispatch<SetStateAction<'split' | 'editor' | 'preview'>>;
  editorRef: RefObject<TypstEditorHandle | null>;
}): {
  activeFile: Binary | null;
  activeFilePath: string;
  activeFileReadOnly: boolean;
  activeContent: string;
  activeFileDirty: boolean;
  loadingFile: boolean;
  draftFiles: Record<string, string>;
  openFile: (file: Binary | null) => void;
  setActiveContent: (next: string) => void;
  markFileSaved: (id: string, content: string) => void;
  getFileDraft: (id: string) => string;
} {
  const [activeFileId, setActiveFileId] = useState<string | null>(null);
  const [fileDrafts, setFileDrafts] = useState<Record<string, string>>({});
  const [savedFiles, setSavedFiles] = useState<Record<string, string>>({});
  const [loadingFile, setLoadingFile] = useState(false);

  const activeFile = useMemo(() => {
    if (activeFileId === BUILTIN_FILE.id) return BUILTIN_FILE;
    return media.find((item) => item.id === activeFileId) ?? null;
  }, [activeFileId, media]);

  const activeFilePath = activeFile ? activeFile.path : 'main.typ';
  const activeFileReadOnly = activeFile?.id === BUILTIN_FILE.id;
  const activeContent = activeFile ? (fileDrafts[activeFile.id] ?? '') : source;
  const activeFileDirty =
    activeFile !== null &&
    !activeFileReadOnly &&
    fileDrafts[activeFile.id] !== undefined &&
    fileDrafts[activeFile.id] !== savedFiles[activeFile.id];

  const draftFiles = useMemo(() => {
    const entries: Record<string, string> = {};
    for (const file of media) {
      const draft = fileDrafts[file.id];
      if (draft !== undefined && draft !== savedFiles[file.id]) {
        entries[file.path] = draft;
      }
    }
    return entries;
  }, [fileDrafts, savedFiles, media]);

  const openFile = useCallback(
    (file: Binary | null) => {
      if (!file) {
        setActiveFileId(null);
        setSelected(null);
        editorRef.current?.focus();
        return;
      }
      setSelected(file.id === BUILTIN_FILE.id ? null : file.id);
      if (!isEditableTextFile(file)) return;
      setActiveFileId(file.id);
      setLayout((current) => (current === 'preview' ? 'split' : current));
      if (fileDrafts[file.id] !== undefined) return;
      setLoadingFile(true);
      void fetch(`/media/${file.id}`)
        .then(async (res) => {
          if (!res.ok) throw new Error('failed to load file');
          const text = await res.text();
          setSavedFiles((prev) => ({ ...prev, [file.id]: text }));
          setFileDrafts((prev) => ({ ...prev, [file.id]: text }));
        })
        .catch(() => {
          setFeedback(`${file.path} を読み込めませんでした。`);
        })
        .finally(() => {
          setLoadingFile(false);
        });
    },
    [editorRef, fileDrafts, setFeedback, setLayout, setSelected]
  );

  const setActiveContent = useCallback(
    (next: string) => {
      if (activeFileReadOnly) return;
      if (activeFile) {
        setFileDrafts((prev) => ({ ...prev, [activeFile.id]: next }));
      } else {
        setSource(next);
      }
    },
    [activeFile, activeFileReadOnly, setSource]
  );

  const markFileSaved = useCallback((id: string, content: string) => {
    setSavedFiles((prev) => ({ ...prev, [id]: content }));
    setFileDrafts((prev) => ({ ...prev, [id]: content }));
    setActiveFileId(id);
  }, []);

  const getFileDraft = useCallback((id: string) => fileDrafts[id] ?? '', [fileDrafts]);

  return {
    activeFile,
    activeFilePath,
    activeFileReadOnly,
    activeContent,
    activeFileDirty,
    loadingFile,
    draftFiles,
    openFile,
    setActiveContent,
    markFileSaved,
    getFileDraft,
  };
}
