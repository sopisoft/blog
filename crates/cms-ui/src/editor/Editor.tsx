'use client';

import { Alert, Anchor, Badge, Button, Group, Loader, Skeleton, Stack, Text } from '@mantine/core';
import { type JSX, lazy, Suspense } from 'react';
import { Link } from 'react-router';
import { FileTree } from '../files/FileTree';
import { LibraryModal } from '../files/LibraryModal';
import type { EditorData } from '../types';
import { EditorProvider, useEditor } from './EditorContext';
import { EditorToolbar } from './EditorToolbar';
import { HistoryDrawer } from './HistoryDrawer';
import { PreviewPane } from './PreviewPane';

const TypstEditor = lazy(async () => ({ default: (await import('../monaco/TypstEditor')).TypstEditor }));

function EditorWorkspace(): JSX.Element {
  const {
    base,
    initialError,
    view,
    activeFile,
    activeFilePath,
    activeFileReadOnly,
    activeContent,
    activeFileDirty,
    loadingFile,
    setActiveContent,
    openFile,
    saveActiveFile,
    busy,
    feedback,
    lspStatus,
    setLspStatus,
    lspKey,
    sidebarOpen,
    layout,
    libraryOpen,
    closeLibrary,
    library,
    libraryStatus,
    editorRef,
    triggerSave,
    mutate,
  } = useEditor();

  return (
    <div className="ide-shell" data-editor>
      <EditorToolbar />

      {(feedback || (initialError && feedback === undefined) || view.pending) && (
        <Stack gap="xs" px="sm" py="xs" className="ide-banners">
          {feedback && (
            <Alert color="indigo" variant="light" py="xs" data-editor-feedback role="status">
              {feedback}
            </Alert>
          )}
          {initialError && feedback === undefined && (
            <Alert color="red" variant="light" py="xs" role="alert">
              <Text component="pre" size="xs" m={0} style={{ whiteSpace: 'pre-wrap' }}>
                {initialError}
              </Text>
            </Alert>
          )}
          {view.pending && (
            <Alert color="orange" variant="light" py="xs">
              <Anchor component={Link} to="/">
                記事一覧で反映を再試行
              </Anchor>
            </Alert>
          )}
        </Stack>
      )}

      <div className="ide-workspace" data-layout={layout} data-sidebar={sidebarOpen ? 'open' : 'closed'}>
        {sidebarOpen && <FileTree />}

        {layout !== 'preview' && (
          <section className="ide-editor-pane">
            <Group justify="space-between" wrap="nowrap" gap="xs" px="sm" mih={36} py={4} className="ide-pane-header">
              <Group gap="xs" wrap="nowrap" miw={0}>
                <Text
                  size="xs"
                  fw={600}
                  ff="monospace"
                  truncate
                  title={activeFilePath}
                  data-active-file={activeFilePath}
                >
                  {activeFilePath}
                </Text>
                {activeFileReadOnly && (
                  <Badge size="xs" variant="light" color="gray" style={{ flexShrink: 0 }}>
                    読み取り専用
                  </Badge>
                )}
                {activeFileDirty && (
                  <Badge size="xs" color="yellow" variant="dot" style={{ flexShrink: 0 }}>
                    未保存
                  </Badge>
                )}
                {loadingFile && <Loader size={12} />}
              </Group>
              <Group gap="xs" wrap="nowrap" style={{ flexShrink: 0 }}>
                {!activeFileReadOnly && activeFilePath.endsWith('.typ') && (
                  <Button
                    size="compact-xs"
                    variant="subtle"
                    color="gray"
                    disabled={busy || loadingFile || lspStatus !== 'ready'}
                    data-format-document
                    onClick={() => editorRef.current?.format()}
                  >
                    フォーマット
                  </Button>
                )}
                {activeFile ? (
                  <>
                    {!activeFileReadOnly && (
                      <Button
                        size="compact-xs"
                        variant="light"
                        disabled={busy || !activeFileDirty}
                        onClick={() => {
                          void saveActiveFile();
                        }}
                      >
                        ファイルを保存
                      </Button>
                    )}
                    <Button size="compact-xs" variant="subtle" color="gray" onClick={() => openFile(null)}>
                      main.typ に戻る
                    </Button>
                  </>
                ) : (
                  <Text size="xs" c="dimmed">
                    Ctrl/Cmd+S で保存
                  </Text>
                )}
              </Group>
            </Group>
            <div className="ide-editor-body">
              <Suspense fallback={<Skeleton h="100%" mih={320} radius={0} />}>
                <TypstEditor
                  ref={editorRef}
                  filePath={activeFilePath}
                  value={activeContent}
                  onChange={setActiveContent}
                  onSave={triggerSave}
                  lspPath={`${base}/lsp`}
                  lspKey={lspKey}
                  articles={view.articles}
                  readOnly={activeFileReadOnly || busy || loadingFile}
                  onLspStatus={setLspStatus}
                />
              </Suspense>
            </div>
          </section>
        )}

        {layout !== 'editor' && <PreviewPane />}
      </div>

      <HistoryDrawer />

      <LibraryModal
        opened={libraryOpen}
        onClose={closeLibrary}
        base={base}
        data={library}
        files={view.media}
        busy={busy}
        feedback={libraryStatus}
        mutate={mutate}
      />
    </div>
  );
}

export function Editor({ initial }: { initial: EditorData }): JSX.Element {
  return (
    <EditorProvider initial={initial}>
      <EditorWorkspace />
    </EditorProvider>
  );
}
