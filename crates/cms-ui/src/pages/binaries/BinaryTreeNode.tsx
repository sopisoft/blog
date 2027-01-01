'use client';

import { Badge, Checkbox, Group, Image, type RenderTreeNodePayload, Text } from '@mantine/core';
import ChevronRight from 'lucide-react/icons/chevron-right';
import FileIcon from 'lucide-react/icons/file';
import FileCode from 'lucide-react/icons/file-code';
import FolderIcon from 'lucide-react/icons/folder';
import FolderOpen from 'lucide-react/icons/folder-open';
import Layers from 'lucide-react/icons/layers';
import { type DragEvent, type JSX, type MouseEvent, useState } from 'react';
import { InlineInput } from '../../files/InlineInput';
import { DIR_PREFIX, FILE_PREFIX, ROOT_NODE_VALUE } from '../../files/tree-data';
import type { BinaryItem } from '../../types';

function itemFullPath(item: BinaryItem): string {
  return item.folder ? `${item.folder}/${item.binary.name}` : item.binary.name;
}

export function BinaryTreeNode({
  payload,
  itemById,
  focusedNode,
  selectedIds,
  renamingNode,
  busy,
  onFocusNode,
  onToggleSelect,
  onOpenMenu,
  onRenameFileCommit,
  onRenameFolderCommit,
  onRenameCancel,
  onDropOsFiles,
}: {
  payload: RenderTreeNodePayload;
  itemById: Map<string, BinaryItem>;
  focusedNode: string | null;
  selectedIds: Set<string>;
  renamingNode: string | null;
  busy: boolean;
  onFocusNode: (value: string) => void;
  onToggleSelect: (id: string) => void;
  onOpenMenu: (event: MouseEvent, folder: string, item: BinaryItem | null, isFolderTarget: boolean) => void;
  onRenameFileCommit: (item: BinaryItem, nextPath: string) => void;
  onRenameFolderCommit: (from: string, nextFolder: string) => void;
  onRenameCancel: () => void;
  onDropOsFiles: (files: File[], targetFolder: string) => void;
}): JSX.Element {
  const { node, expanded, hasChildren, elementProps } = payload;
  const [osDragOver, setOsDragOver] = useState(false);

  const isRoot = node.value === ROOT_NODE_VALUE;
  const isDir = node.value.startsWith(DIR_PREFIX);
  const dirPath = isDir ? node.value.slice(DIR_PREFIX.length).replace(/\/$/, '') : '';
  const fileId = node.value.startsWith(FILE_PREFIX) ? node.value.slice(FILE_PREFIX.length) : null;
  const item = fileId ? (itemById.get(fileId) ?? null) : null;
  const isFocused = focusedNode === node.value;
  const isChecked = fileId !== null && selectedIds.has(fileId);
  const isRenaming = renamingNode === node.value;
  const usageCount = item ? Object.keys(item.articles).length : 0;

  function targetFolderForDrop(): string {
    if (isRoot) return '';
    if (isDir) return dirPath;
    return item?.folder ?? '';
  }

  function handleDragOver(event: DragEvent<HTMLDivElement>): void {
    if (event.dataTransfer.types.includes('Files')) {
      event.preventDefault();
      event.stopPropagation();
      setOsDragOver(true);
      return;
    }
    elementProps.onDragOver?.(event);
  }

  function handleDragLeave(event: DragEvent<HTMLDivElement>): void {
    if (osDragOver) setOsDragOver(false);
    elementProps.onDragLeave?.(event);
  }

  function handleDrop(event: DragEvent<HTMLDivElement>): void {
    if (event.dataTransfer.types.includes('Files')) {
      event.preventDefault();
      event.stopPropagation();
      setOsDragOver(false);
      const dropped = Array.from(event.dataTransfer.files);
      if (dropped.length > 0 && !busy) {
        onDropOsFiles(dropped, targetFolderForDrop());
      }
      return;
    }
    elementProps.onDrop?.(event);
  }

  return (
    <Group
      gap={6}
      wrap="nowrap"
      py={3}
      {...elementProps}
      draggable={!isRoot && !isRenaming}
      className={`${elementProps.className} ide-tree-row`}
      data-active={isFocused || isChecked || undefined}
      data-os-drop={osDragOver || undefined}
      onClick={(event) => {
        elementProps.onClick(event);
        onFocusNode(node.value);
        if (fileId && (event.metaKey || event.ctrlKey)) {
          onToggleSelect(fileId);
        }
      }}
      onContextMenu={(event) => {
        onFocusNode(node.value);
        if (isRoot) {
          onOpenMenu(event, '', null, true);
        } else if (isDir) {
          onOpenMenu(event, dirPath, null, true);
        } else if (item) {
          onOpenMenu(event, item.folder, item, false);
        }
      }}
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
    >
      {fileId && (
        <Checkbox
          size="xs"
          checked={isChecked}
          aria-label={`${item?.binary.name ?? fileId} を選択`}
          onClick={(event) => event.stopPropagation()}
          onChange={() => onToggleSelect(fileId)}
        />
      )}

      {isRoot ? (
        <Layers size={15} />
      ) : isDir ? (
        <>
          <ChevronRight
            size={13}
            style={{
              transform: expanded && hasChildren ? 'rotate(90deg)' : undefined,
              transition: 'transform 120ms ease',
              flexShrink: 0,
            }}
          />
          {expanded ? <FolderOpen size={15} /> : <FolderIcon size={15} />}
        </>
      ) : item?.binary.mime.startsWith('image/') ? (
        <Image src={`/media/${item.binary.id}`} alt={item.binary.name} w={18} h={18} radius={3} fit="cover" />
      ) : item?.binary.name.endsWith('.typ') || item?.binary.name.endsWith('.bib') ? (
        <FileCode size={15} />
      ) : (
        <FileIcon size={15} />
      )}

      {isRenaming && item ? (
        <InlineInput
          initialValue={itemFullPath(item)}
          ariaLabel="ファイル名またはパスを変更"
          onCommit={(nextPath) => onRenameFileCommit(item, nextPath)}
          onCancel={onRenameCancel}
        />
      ) : isRenaming && isDir ? (
        <InlineInput
          initialValue={dirPath}
          ariaLabel="フォルダ名を変更"
          onCommit={(nextFolder) => onRenameFolderCommit(dirPath, nextFolder)}
          onCancel={onRenameCancel}
        />
      ) : (
        <Text size="xs" fw={isRoot || isDir ? 600 : 400} truncate style={{ flex: 1 }}>
          {node.label}
        </Text>
      )}

      {item && !isRenaming && (
        <Badge size="xs" variant="light" color={usageCount === 0 ? 'gray' : 'indigo'}>
          {usageCount === 0 ? '未使用' : `${usageCount}件`}
        </Badge>
      )}
    </Group>
  );
}
