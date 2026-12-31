'use client';

import { Group, type RenderTreeNodePayload, Text } from '@mantine/core';
import ChevronRight from 'lucide-react/icons/chevron-right';
import File from 'lucide-react/icons/file';
import FileCode from 'lucide-react/icons/file-code';
import FolderIcon from 'lucide-react/icons/folder';
import FolderOpen from 'lucide-react/icons/folder-open';
import ImageIcon from 'lucide-react/icons/image';
import type { JSX, MouseEvent } from 'react';
import { BUILTIN_FILE } from '../editor/EditorContext';
import type { Binary } from '../types';
import { InlineInput } from './InlineInput';
import { BUILTIN_NODE_VALUE, DIR_PREFIX, FILE_PREFIX, MAIN_NODE_VALUE, parentFolder } from './tree-data';

function fileIcon(file: Binary): JSX.Element {
  if (file.mime.startsWith('image/')) return <ImageIcon size={15} />;
  if (file.path.endsWith('.typ') || file.path.endsWith('.bib')) return <FileCode size={15} />;
  return <File size={15} />;
}

export function TreeNodeRow({
  payload,
  files,
  activeFilePath,
  selected,
  renamingId,
  onSelect,
  onOpenFile,
  onOpenMenu,
  onRenameCommit,
  onRenameCancel,
}: {
  payload: RenderTreeNodePayload;
  files: Binary[];
  activeFilePath: string;
  selected: string | null;
  renamingId: string | null;
  onSelect: (id: string | null) => void;
  onOpenFile: (file: Binary | null) => void;
  onOpenMenu: (event: MouseEvent, folderPrefix: string, targetFile: Binary | null) => void;
  onRenameCommit: (file: Binary, nextPath: string) => void;
  onRenameCancel: () => void;
}): JSX.Element {
  const { node, expanded, hasChildren, elementProps } = payload;
  const isMain = node.value === MAIN_NODE_VALUE;
  const isBuiltin = node.value === BUILTIN_NODE_VALUE;
  const isDir = node.value.startsWith(DIR_PREFIX);
  const fileId = node.value.startsWith(FILE_PREFIX) ? node.value.slice(FILE_PREFIX.length) : null;
  const file = fileId ? (files.find((item) => item.id === fileId) ?? null) : null;
  const isActive =
    (isMain && activeFilePath === 'main.typ' && selected === null) ||
    (isBuiltin && activeFilePath === BUILTIN_FILE.path) ||
    (fileId !== null && selected === fileId);

  return (
    <Group
      gap={6}
      wrap="nowrap"
      py={3}
      {...elementProps}
      draggable={Boolean(file) && renamingId !== fileId}
      className={`${elementProps.className} ide-tree-row`}
      data-active={isActive || undefined}
      data-select-file={fileId ?? undefined}
      onClick={(event) => {
        elementProps.onClick(event);
        if (isMain) {
          onOpenFile(null);
        } else if (isBuiltin) {
          onOpenFile(BUILTIN_FILE);
        } else if (file) {
          onOpenFile(file);
        }
      }}
      onContextMenu={(event) => {
        if (isBuiltin) {
          event.stopPropagation();
        } else if (isDir) {
          onOpenMenu(event, node.value.slice(DIR_PREFIX.length), null);
        } else if (file) {
          onSelect(file.id);
          onOpenMenu(event, parentFolder(file.path), file);
        } else {
          onOpenMenu(event, '', null);
        }
      }}
    >
      {hasChildren ? (
        <>
          <ChevronRight
            size={13}
            style={{
              transform: expanded ? 'rotate(90deg)' : undefined,
              transition: 'transform 120ms ease',
              flexShrink: 0,
            }}
          />
          {expanded ? <FolderOpen size={15} /> : <FolderIcon size={15} />}
        </>
      ) : isMain || isBuiltin ? (
        <FileCode size={15} />
      ) : file ? (
        fileIcon(file)
      ) : (
        <File size={15} />
      )}

      {file && renamingId === file.id ? (
        <InlineInput
          initialValue={file.path}
          ariaLabel="ファイル名を変更"
          onCommit={(nextPath) => onRenameCommit(file, nextPath)}
          onCancel={onRenameCancel}
        />
      ) : (
        <Text
          size="xs"
          fw={isMain ? 600 : 400}
          truncate
          title={isBuiltin ? '組み込みファイル（読み取り専用）' : (file?.path ?? String(node.label))}
        >
          {node.label}
        </Text>
      )}
    </Group>
  );
}
