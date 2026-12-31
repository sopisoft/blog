'use client';

import { Divider, NavLink, Paper, Stack } from '@mantine/core';
import FilePlus from 'lucide-react/icons/file-plus';
import FolderPlus from 'lucide-react/icons/folder-plus';
import Pencil from 'lucide-react/icons/pencil';
import Plus from 'lucide-react/icons/plus';
import Trash2 from 'lucide-react/icons/trash-2';
import Upload from 'lucide-react/icons/upload';
import { type JSX, useEffect } from 'react';
import type { Binary } from '../types';
import { fileReference } from './FileInspector';

export type ContextMenuState = {
  x: number;
  y: number;
  folderPrefix: string;
  file: Binary | null;
};

export function ExplorerContextMenu({
  state,
  onClose,
  onCreateFile,
  onUploadFile,
  onOpenLibrary,
  onInsertReference,
  onRenameFile,
  onDetachFile,
}: {
  state: ContextMenuState | null;
  onClose: () => void;
  onCreateFile: (folderPrefix: string) => void;
  onUploadFile: (folderPrefix: string) => void;
  onOpenLibrary: () => void;
  onInsertReference: (file: Binary) => void;
  onRenameFile: (file: Binary) => void;
  onDetachFile: (file: Binary) => void;
}): JSX.Element | null {
  useEffect(() => {
    if (!state) return;
    function close(): void {
      onClose();
    }
    function onKeyDown(event: KeyboardEvent): void {
      if (event.key === 'Escape') onClose();
    }
    window.addEventListener('click', close);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('click', close);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [state, onClose]);

  if (!state) return null;

  return (
    <Paper
      withBorder
      shadow="md"
      radius="md"
      p={4}
      role="menu"
      data-explorer-context-menu
      style={{ position: 'fixed', top: state.y, left: state.x, zIndex: 400, minWidth: 200 }}
      onClick={(event) => event.stopPropagation()}
    >
      <Stack gap={2}>
        {state.file && (
          <>
            {fileReference(state.file) && (
              <NavLink
                label="本文に参照を挿入"
                leftSection={<Plus size={14} />}
                py={6}
                onClick={() => {
                  onInsertReference(state.file!);
                  onClose();
                }}
              />
            )}
            <NavLink
              label="名前の変更 / 移動 (F2)"
              leftSection={<Pencil size={14} />}
              py={6}
              onClick={() => {
                onRenameFile(state.file!);
                onClose();
              }}
            />
            <NavLink
              label="参照を解除"
              leftSection={<Trash2 size={14} />}
              c="red"
              py={6}
              onClick={() => {
                onDetachFile(state.file!);
                onClose();
              }}
            />
            <Divider my={2} />
          </>
        )}
        <NavLink
          label="新しいファイル"
          leftSection={<FilePlus size={14} />}
          py={6}
          onClick={() => {
            onCreateFile(state.folderPrefix);
            onClose();
          }}
        />
        <NavLink
          label="ファイルをアップロード"
          leftSection={<Upload size={14} />}
          py={6}
          onClick={() => {
            onUploadFile(state.folderPrefix);
            onClose();
          }}
        />
        <Divider my={2} />
        <NavLink
          label="バイナリ一覧から追加"
          leftSection={<FolderPlus size={14} />}
          py={6}
          onClick={() => {
            onOpenLibrary();
            onClose();
          }}
        />
      </Stack>
    </Paper>
  );
}
