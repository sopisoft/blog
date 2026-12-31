'use client';

import { ActionIcon, Group, ScrollArea, Text, Tooltip, Tree, useTree } from '@mantine/core';
import FilePlus from 'lucide-react/icons/file-plus';
import Library from 'lucide-react/icons/library';
import { type ChangeEvent, type JSX, type MouseEvent, useEffect, useMemo, useRef, useState } from 'react';
import { useEditor } from '../editor/EditorContext';
import type { Binary } from '../types';
import { type ContextMenuState, ExplorerContextMenu } from './ExplorerContextMenu';
import { FileInspector, fileReference } from './FileInspector';
import { InlineInput } from './InlineInput';
import { buildTreeData, defaultFileContent, DIR_PREFIX, resolveDropMove } from './tree-data';
import { TreeNodeRow } from './TreeNodeRow';

export function FileTree(): JSX.Element {
  const {
    view,
    activeFilePath,
    selected,
    setSelected,
    openFile,
    editorRef,
    busy,
    openLibrary,
    uploadAndAttach,
    moveFile,
    detachFile,
  } = useEditor();
  const files = view.media;
  const treeData = useMemo(() => buildTreeData(files), [files]);
  const tree = useTree();

  const knownDirsRef = useRef<Set<string>>(new Set());
  useEffect(() => {
    for (const item of files) {
      const parts = item.path.split('/').slice(0, -1);
      for (let idx = 0; idx < parts.length; idx += 1) {
        const dirKey = `${DIR_PREFIX}${parts.slice(0, idx + 1).join('/')}/`;
        if (!knownDirsRef.current.has(dirKey)) {
          knownDirsRef.current.add(dirKey);
          tree.expand(dirKey);
        }
      }
    }
  }, [files, tree]);

  const [menu, setMenu] = useState<ContextMenuState | null>(null);
  const [creatingPrefix, setCreatingPrefix] = useState<string | null>(null);
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const uploadPrefixRef = useRef('');
  const uploadInputRef = useRef<HTMLInputElement>(null);

  const selectedFile = files.find((item) => item.id === selected) ?? null;

  function openMenu(event: MouseEvent, folderPrefix: string, targetFile: Binary | null): void {
    event.preventDefault();
    event.stopPropagation();
    setMenu({ x: event.clientX, y: event.clientY, folderPrefix, file: targetFile });
  }

  function handleFileSelected(event: ChangeEvent<HTMLInputElement>): void {
    const picked = event.currentTarget.files?.[0];
    event.currentTarget.value = '';
    if (!picked) return;
    void uploadAndAttach(picked, `${uploadPrefixRef.current}${picked.name}`);
  }

  function handleCreateCommit(virtualPath: string): void {
    setCreatingPrefix(null);
    const filename = virtualPath.split('/').pop() ?? virtualPath;
    const initialText = defaultFileContent(virtualPath);
    const textFile = new globalThis.File([initialText], filename, {
      type: 'text/plain;charset=utf-8',
    });
    void uploadAndAttach(textFile, virtualPath, initialText);
  }

  return (
    <aside className="ide-sidebar" aria-label="ファイルツリー">
      <Group justify="space-between" px="sm" h={36} className="ide-pane-header">
        <Text size="xs" fw={700} tt="uppercase" c="dimmed">
          エクスプローラー
        </Text>
        <Group gap={2}>
          <Tooltip label="新しいファイル">
            <ActionIcon
              variant="subtle"
              size="sm"
              aria-label="新しいファイル"
              data-new-file
              onClick={() => setCreatingPrefix('')}
            >
              <FilePlus size={15} />
            </ActionIcon>
          </Tooltip>
          <Tooltip label="バイナリ一覧を開く">
            <ActionIcon variant="subtle" size="sm" aria-label="バイナリ一覧" data-open-library onClick={openLibrary}>
              <Library size={15} />
            </ActionIcon>
          </Tooltip>
        </Group>
      </Group>

      <input ref={uploadInputRef} type="file" hidden data-explorer-upload-input onChange={handleFileSelected} />

      <ScrollArea className="ide-sidebar-tree" p="xs" data-files onContextMenu={(event) => openMenu(event, '', null)}>
        {creatingPrefix !== null && (
          <Group gap={6} px={6} py={4} mb={4}>
            <FilePlus size={14} />
            <InlineInput
              initialValue={creatingPrefix}
              placeholder="例: lib.typ / refs.bib"
              ariaLabel="新しいファイルのパス"
              onCommit={handleCreateCommit}
              onCancel={() => setCreatingPrefix(null)}
            />
          </Group>
        )}

        <Tree
          data={treeData}
          tree={tree}
          levelOffset={14}
          withLines
          onKeyDown={(event) => {
            if (event.key === 'F2' && selectedFile && !renamingId) {
              event.preventDefault();
              setRenamingId(selectedFile.id);
            }
          }}
          allowDrop={({ draggedNode, targetNode, position }) =>
            resolveDropMove(draggedNode, targetNode, position, files) !== null
          }
          onDragDrop={({ draggedNode, targetNode, position }) => {
            const move = resolveDropMove(draggedNode, targetNode, position, files);
            if (move) void moveFile(move.id, move.newPath);
          }}
          renderNode={(payload) => (
            <TreeNodeRow
              payload={payload}
              files={files}
              activeFilePath={activeFilePath}
              selected={selected}
              renamingId={renamingId}
              onSelect={setSelected}
              onOpenFile={openFile}
              onOpenMenu={openMenu}
              onRenameCommit={(file, nextPath) => {
                setRenamingId(null);
                if (nextPath !== file.path) void moveFile(file.id, nextPath);
              }}
              onRenameCancel={() => setRenamingId(null)}
            />
          )}
        />
      </ScrollArea>

      {selectedFile && (
        <FileInspector
          file={selectedFile}
          busy={busy}
          onInsert={(reference) => editorRef.current?.insert(reference)}
          onStartRename={() => setRenamingId(selectedFile.id)}
          onDetach={() => {
            void detachFile(selectedFile.id, selectedFile.name);
          }}
        />
      )}

      <ExplorerContextMenu
        state={menu}
        onClose={() => setMenu(null)}
        onCreateFile={(folderPrefix) => {
          if (folderPrefix) tree.expand(`${DIR_PREFIX}${folderPrefix}`);
          setCreatingPrefix(folderPrefix);
        }}
        onUploadFile={(folderPrefix) => {
          uploadPrefixRef.current = folderPrefix;
          uploadInputRef.current?.click();
        }}
        onOpenLibrary={openLibrary}
        onInsertReference={(targetFile) => {
          const reference = fileReference(targetFile);
          if (reference) editorRef.current?.insert(reference);
        }}
        onRenameFile={(targetFile) => setRenamingId(targetFile.id)}
        onDetachFile={(targetFile) => {
          void detachFile(targetFile.id, targetFile.name);
        }}
      />
    </aside>
  );
}
