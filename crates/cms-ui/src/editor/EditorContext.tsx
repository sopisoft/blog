'use client';

import {
  createContext,
  type JSX,
  type ReactNode,
  use,
  useCallback,
  useMemo,
  useOptimistic,
  useRef,
  useState,
} from 'react';
import type { LspStatus } from '../lsp/types';
import type { TypstEditorHandle } from '../monaco/TypstEditor';
import type { EditorData, LibraryData } from '../types';
import type { EditorContextValue, EditorLayout } from './context-types';
import { useEditorActions } from './useEditorActions';
import { useEditorShortcuts } from './useEditorShortcuts';
import { useLivePreview } from './useLivePreview';
import { BUILTIN_FILE, useOpenFiles } from './useOpenFiles';

export { BUILTIN_FILE };
export type { EditorContextValue, EditorLayout };

const EditorContext = createContext<EditorContextValue | null>(null);

export function useEditor(): EditorContextValue {
  const ctx = use(EditorContext);
  if (!ctx) throw new Error('useEditor must be used inside EditorProvider');
  return ctx;
}

export function EditorProvider({ initial, children }: { initial: EditorData; children: ReactNode }): JSX.Element {
  const [view, setView] = useState(initial);
  const [displayStatus, setOptimisticStatus] = useOptimistic(view.status);
  const [title, setTitle] = useState(initial.title);
  const [source, setSource] = useState(initial.source);
  const [urlSlug, setUrlSlug] = useState(initial.urlSlug);
  const [description, setDescription] = useState(initial.description ?? '');
  const [tags, setTags] = useState<string[]>(initial.tags ?? []);
  const [feedback, setFeedback] = useState<ReactNode>();
  const [libraryOpen, setLibraryOpen] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [layout, setLayout] = useState<EditorLayout>('split');
  const [library, setLibrary] = useState<LibraryData | null>(null);
  const [libraryStatus, setLibraryStatus] = useState<ReactNode>();
  const [selected, setSelected] = useState<string | null>(null);
  const [lspStatus, setLspStatus] = useState<LspStatus>('connecting');

  const formRef = useRef<HTMLFormElement>(null);
  const editorRef = useRef<TypstEditorHandle>(null);
  const leavingRef = useRef(false);
  const base = `/articles/${initial.slug}`;

  const {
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
  } = useOpenFiles({
    media: view.media,
    source,
    setSource,
    setSelected,
    setFeedback,
    setLayout,
    editorRef,
  });

  const tagsChanged = tags.join(',') !== (view.tags ?? []).join(',');
  const dirty =
    view.dirty ||
    title !== view.title ||
    source !== view.source ||
    urlSlug !== view.urlSlug ||
    description !== (view.description ?? '') ||
    tagsChanged ||
    activeFileDirty;
  const lspKey = useMemo(() => view.media.map((file) => `${file.id}:${file.path}`).join('|'), [view.media]);

  const { preview, setPreview, previewStatus } = useLivePreview({
    base,
    busy: false,
    revision: view.revision,
    title,
    source,
    draftFiles,
    initialPreview: initial.preview,
  });

  const {
    busy,
    pendingAction,
    refreshLibrary,
    mutate,
    submit,
    uploadAndAttach,
    saveFileContent,
    moveFile,
    detachFile,
  } = useEditorActions({
    base,
    view,
    dirty,
    libraryOpen,
    formRef,
    leavingRef,
    setView,
    setOptimisticStatus,
    setFeedback,
    setPreview,
    setLibrary,
    setLibraryStatus,
    setSelected,
  });

  const saveActiveFile = useCallback(async () => {
    if (!activeFile || activeFileReadOnly || busy) return;
    const content = getFileDraft(activeFile.id);
    const newId = await saveFileContent(activeFile.id, content);
    if (newId) markFileSaved(newId, content);
  }, [activeFile, activeFileReadOnly, busy, getFileDraft, markFileSaved, saveFileContent]);

  const handleUploadAndAttach = useCallback(
    async (file: File, virtualPath: string, initialText?: string) => {
      const id = await uploadAndAttach(file, virtualPath);
      if (id && initialText !== undefined) markFileSaved(id, initialText);
    },
    [markFileSaved, uploadAndAttach]
  );

  const triggerSave = useCallback(() => {
    if (busy || libraryOpen) return;
    if (activeFile) {
      void saveActiveFile();
      return;
    }
    formRef.current?.requestSubmit(formRef.current.querySelector<HTMLButtonElement>('[value=save]') ?? undefined);
  }, [activeFile, busy, libraryOpen, saveActiveFile]);

  useEditorShortcuts({ dirty, busy, libraryOpen, leaving: leavingRef, onSave: triggerSave });

  const value: EditorContextValue = {
    base,
    initialError: initial.error,
    view,
    displayStatus,
    title,
    setTitle,
    urlSlug,
    setUrlSlug,
    description,
    setDescription,
    tags,
    setTags,
    source,
    setSource,
    activeFile,
    activeFilePath,
    activeFileReadOnly,
    activeContent,
    activeFileDirty,
    loadingFile,
    setActiveContent,
    openFile,
    saveActiveFile,
    dirty,
    busy,
    pendingAction,
    feedback,
    preview,
    previewStatus,
    lspStatus,
    setLspStatus,
    lspKey,
    sidebarOpen,
    toggleSidebar: () => setSidebarOpen((open) => !open),
    layout,
    setLayout,
    historyOpen,
    setHistoryOpen,
    libraryOpen,
    openLibrary: () => {
      setLibraryOpen(true);
      void refreshLibrary();
    },
    closeLibrary: () => setLibraryOpen(false),
    library,
    libraryStatus,
    selected,
    setSelected,
    formRef,
    editorRef,
    triggerSave,
    mutate,
    submit,
    uploadAndAttach: handleUploadAndAttach,
    moveFile,
    detachFile,
  };

  return <EditorContext value={value}>{children}</EditorContext>;
}
