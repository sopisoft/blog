'use client';

import { Divider, NavLink, Paper, Stack } from '@mantine/core';
import FolderPlus from 'lucide-react/icons/folder-plus';
import Pencil from 'lucide-react/icons/pencil';
import Trash2 from 'lucide-react/icons/trash-2';
import Upload from 'lucide-react/icons/upload';
import { type JSX, useEffect } from 'react';
import type { BinaryItem } from '../../types';

export type BinaryMenuState = {
  x: number;
  y: number;
  folder: string;
  item: BinaryItem | null;
  isFolderTarget: boolean;
};

export function BinaryContextMenu({
  state,
  onClose,
  onRenameFile,
  onRenameFolder,
  onCreateFolder,
  onUploadToFolder,
  onDeleteFile,
}: {
  state: BinaryMenuState | null;
  onClose: () => void;
  onRenameFile: (item: BinaryItem) => void;
  onRenameFolder: (folder: string) => void;
  onCreateFolder: (parentFolder: string) => void;
  onUploadToFolder: (folder: string) => void;
  onDeleteFile: (item: BinaryItem) => void;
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

  const canDelete = state.item !== null && Object.keys(state.item.articles).length === 0;

  return (
    <Paper
      withBorder
      shadow="md"
      radius="md"
      p={4}
      role="menu"
      style={{ position: 'fixed', top: state.y, left: state.x, zIndex: 400, minWidth: 210 }}
      onClick={(event) => event.stopPropagation()}
    >
      <Stack gap={2}>
        {state.item && (
          <>
            <NavLink
              label="名前の変更 / 移動 (F2)"
              leftSection={<Pencil size={14} />}
              py={6}
              onClick={() => {
                onRenameFile(state.item!);
                onClose();
              }}
            />
            {canDelete && (
              <NavLink
                label="削除"
                leftSection={<Trash2 size={14} />}
                c="red"
                py={6}
                onClick={() => {
                  onDeleteFile(state.item!);
                  onClose();
                }}
              />
            )}
            <Divider my={2} />
          </>
        )}
        {state.isFolderTarget && state.folder !== '' && (
          <>
            <NavLink
              label="フォルダ名を変更 / 移動 (F2)"
              leftSection={<Pencil size={14} />}
              py={6}
              onClick={() => {
                onRenameFolder(state.folder);
                onClose();
              }}
            />
            <Divider my={2} />
          </>
        )}
        <NavLink
          label={state.folder ? 'サブフォルダを作成' : '新しいフォルダを作成'}
          leftSection={<FolderPlus size={14} />}
          py={6}
          onClick={() => {
            onCreateFolder(state.folder);
            onClose();
          }}
        />
        <NavLink
          label="ここへアップロード"
          leftSection={<Upload size={14} />}
          py={6}
          onClick={() => {
            onUploadToFolder(state.folder);
            onClose();
          }}
        />
      </Stack>
    </Paper>
  );
}
