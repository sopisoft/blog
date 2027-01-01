'use client';

import {
  ActionIcon,
  Alert,
  Badge,
  Button,
  Checkbox,
  Divider,
  Group,
  Paper,
  SegmentedControl,
  Stack,
  TextInput,
  Title,
  Tooltip,
  Tree,
  useTree,
} from '@mantine/core';
import ArrowLeft from 'lucide-react/icons/arrow-left';
import FolderPlus from 'lucide-react/icons/folder-plus';
import Search from 'lucide-react/icons/search';
import { type ChangeEvent, type JSX, useDeferredValue, useEffect, useMemo, useRef, useState } from 'react';
import { Link, useRevalidator } from 'react-router';
import { useConfirm } from '../../components/ConfirmProvider';
import { InlineInput } from '../../files/InlineInput';
import {
  buildFolderTreeNodes,
  DIR_PREFIX,
  FILE_PREFIX,
  resolveBinaryDrop,
  ROOT_NODE_VALUE,
} from '../../files/tree-data';
import type { BinaryItem } from '../../types';
import { BinaryContextMenu, type BinaryMenuState } from './BinaryContextMenu';
import { BinaryInspector } from './BinaryInspector';
import { BinaryTreeNode } from './BinaryTreeNode';
import { BulkActionBar } from './BulkActionBar';
import { UploadDropzone } from './UploadDropzone';

type UsageFilter = 'all' | 'used' | 'unused';

async function readErrorMessage(response: Response, fallback: string): Promise<string> {
  if (response.headers.get('content-type')?.includes('application/json')) {
    const payload = (await response.json()) as { message?: string };
    if (payload.message) return payload.message;
  }
  return fallback;
}

export function BinariesPage({ items }: { items: BinaryItem[] }): JSX.Element {
  const [query, setQuery] = useState('');
  const [usageFilter, setUsageFilter] = useState<UsageFilter>('all');
  const [extraFolders, setExtraFolders] = useState<string[]>([]);
  const [creatingFolderPrefix, setCreatingFolderPrefix] = useState<string | null>(null);
  const [focusedNode, setFocusedNode] = useState<string | null>(null);
  const [renamingNode, setRenamingNode] = useState<string | null>(null);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set());
  const [menu, setMenu] = useState<BinaryMenuState | null>(null);
  const [busy, setBusy] = useState(false);
  const [uploadProgress, setUploadProgress] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const uploadTargetRef = useRef('');
  const uploadInputRef = useRef<HTMLInputElement | null>(null);
  const knownDirsRef = useRef<Set<string>>(new Set());
  const tree = useTree();
  const confirm = useConfirm();
  const revalidator = useRevalidator();

  const deferredQuery = useDeferredValue(query);
  const normalized = deferredQuery.trim().toLocaleLowerCase();
  const unusedCount = items.filter((item) => Object.keys(item.articles).length === 0).length;
  const itemById = useMemo(() => new Map(items.map((item) => [item.binary.id, item])), [items]);

  const folders = useMemo(() => {
    const set = new Set<string>(extraFolders);
    for (const item of items) {
      if (item.folder !== '') set.add(item.folder);
    }
    return Array.from(set).toSorted((a, b) => a.localeCompare(b));
  }, [items, extraFolders]);

  const filtered = useMemo(
    () =>
      items.filter(({ binary, folder, articles }) => {
        const usages = Object.entries(articles);
        if (usageFilter === 'used' && usages.length === 0) return false;
        if (usageFilter === 'unused' && usages.length > 0) return false;
        if (!normalized) return true;
        return (
          binary.name.toLocaleLowerCase().includes(normalized) ||
          binary.id.toLocaleLowerCase().includes(normalized) ||
          binary.mime.toLocaleLowerCase().includes(normalized) ||
          folder.toLocaleLowerCase().includes(normalized) ||
          usages.some(
            ([slug, usage]) =>
              slug.toLocaleLowerCase().includes(normalized) ||
              (usage.title ?? '').toLocaleLowerCase().includes(normalized)
          )
        );
      }),
    [items, usageFilter, normalized]
  );

  const treeData = useMemo(() => {
    const entries = filtered.map((item) => ({
      id: item.binary.id,
      path: item.folder ? `${item.folder}/${item.binary.name}` : item.binary.name,
    }));
    const emptyDirs = normalized || usageFilter !== 'all' ? [] : extraFolders;
    return [{ value: ROOT_NODE_VALUE, label: 'ルート' }, ...buildFolderTreeNodes(entries, emptyDirs)];
  }, [filtered, extraFolders, normalized, usageFilter]);

  useEffect(() => {
    for (const folder of folders) {
      const parts = folder.split('/');
      for (let idx = 0; idx < parts.length; idx += 1) {
        const key = `${DIR_PREFIX}${parts.slice(0, idx + 1).join('/')}/`;
        if (!knownDirsRef.current.has(key)) {
          knownDirsRef.current.add(key);
          tree.expand(key);
        }
      }
    }
  }, [folders, tree]);

  const activeSelected = Array.from(selectedIds).filter((id) => itemById.has(id));
  const deletableSelected = items.filter(
    (item) => selectedIds.has(item.binary.id) && Object.keys(item.articles).length === 0
  );
  const allFilteredSelected = filtered.length > 0 && filtered.every((item) => selectedIds.has(item.binary.id));
  const someFilteredSelected = !allFilteredSelected && filtered.some((item) => selectedIds.has(item.binary.id));

  const focusedItem = focusedNode?.startsWith(FILE_PREFIX)
    ? (itemById.get(focusedNode.slice(FILE_PREFIX.length)) ?? null)
    : null;
  const currentUploadFolder = focusedNode?.startsWith(DIR_PREFIX)
    ? focusedNode.slice(DIR_PREFIX.length).replace(/\/$/, '')
    : (focusedItem?.folder ?? '');

  function toggleSelect(id: string): void {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function toggleSelectAll(): void {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (allFilteredSelected) {
        for (const item of filtered) next.delete(item.binary.id);
      } else {
        for (const item of filtered) next.add(item.binary.id);
      }
      return next;
    });
  }

  async function uploadFiles(files: File[], folder: string): Promise<void> {
    setBusy(true);
    setError(null);
    let uploaded = 0;
    const errors: string[] = [];
    try {
      for (const [index, file] of files.entries()) {
        setUploadProgress(`アップロード中 (${index + 1}/${files.length}): ${file.name}`);
        const form = new FormData();
        if (folder !== '') form.append('folder', folder);
        form.append('file', file);
        const response = await fetch('/binaries/upload', { method: 'POST', body: form });
        if (response.ok) uploaded += 1;
        else errors.push(`${file.name}: ${await readErrorMessage(response, '失敗')}`);
      }
      if (errors.length > 0) {
        setError(`${uploaded}件成功 / エラー: ${errors.join('、')}`);
      }
      await revalidator.revalidate();
    } catch {
      setError('アップロード中に通信エラーが発生しました。');
    } finally {
      setUploadProgress(null);
      setBusy(false);
    }
  }

  async function handleRenameFile(item: BinaryItem, nextPath: string): Promise<void> {
    setRenamingNode(null);
    const cleaned = nextPath.trim().replace(/^\/+|\/+$/g, '');
    if (!cleaned) return;
    const slash = cleaned.lastIndexOf('/');
    const folder = slash === -1 ? '' : cleaned.slice(0, slash);
    const name = slash === -1 ? cleaned : cleaned.slice(slash + 1);
    if (name === item.binary.name && folder === item.folder) return;

    setBusy(true);
    setError(null);
    try {
      const response = await fetch(`/binaries/${item.binary.id}/rename`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        body: new URLSearchParams({ name, folder }),
      });
      if (!response.ok) {
        setError(await readErrorMessage(response, '名前を変更できませんでした。'));
        return;
      }
      await revalidator.revalidate();
    } catch {
      setError('名前変更中に通信エラーが発生しました。');
    } finally {
      setBusy(false);
    }
  }

  async function handleMoveFolder(from: string, to: string): Promise<void> {
    setRenamingNode(null);
    const nextTo = to.trim().replace(/^\/+|\/+$/g, '');
    if (nextTo === from) return;
    setExtraFolders((prev) =>
      prev
        .map((folder) => {
          if (folder === from) return nextTo;
          if (folder.startsWith(`${from}/`)) {
            const rest = folder.slice(from.length + 1);
            return nextTo ? `${nextTo}/${rest}` : rest;
          }
          return folder;
        })
        .filter(Boolean)
    );
    setBusy(true);
    setError(null);
    try {
      const response = await fetch('/binaries/move-folder', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ from, to: nextTo }),
      });
      if (!response.ok) {
        setError(await readErrorMessage(response, 'フォルダを移動できませんでした。'));
        return;
      }
      await revalidator.revalidate();
    } catch {
      setError('フォルダ移動中に通信エラーが発生しました。');
    } finally {
      setBusy(false);
    }
  }

  async function handleMoveFiles(ids: string[], folder: string): Promise<void> {
    setBusy(true);
    setError(null);
    try {
      const response = await fetch('/binaries/bulk-move', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ ids, folder }),
      });
      if (!response.ok) {
        setError(await readErrorMessage(response, '移動できませんでした。'));
        return;
      }
      setSelectedIds(new Set());
      await revalidator.revalidate();
    } catch {
      setError('移動中に通信エラーが発生しました。');
    } finally {
      setBusy(false);
    }
  }

  async function handleBulkDelete(): Promise<void> {
    const ids = deletableSelected.map((item) => item.binary.id);
    if (ids.length === 0) return;
    const ok = await confirm({
      title: '未使用バイナリを一括削除',
      message: `選択中の未使用バイナリ ${ids.length}件を削除しますか？この操作は元に戻せません。`,
      confirmLabel: '削除',
      color: 'red',
    });
    if (!ok) return;
    setBusy(true);
    setError(null);
    try {
      const response = await fetch('/binaries/bulk-delete', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ ids }),
      });
      if (!response.ok) {
        setError(await readErrorMessage(response, '一括削除に失敗しました。'));
        return;
      }
      setSelectedIds(new Set());
      await revalidator.revalidate();
    } catch {
      setError('削除中に通信エラーが発生しました。');
    } finally {
      setBusy(false);
    }
  }

  async function handleDelete(item: BinaryItem): Promise<void> {
    const ok = await confirm({
      title: 'バイナリを削除',
      message: `「${item.binary.name}」を削除しますか？この操作は元に戻せません。`,
      confirmLabel: '削除',
      color: 'red',
    });
    if (!ok) return;
    setBusy(true);
    setError(null);
    try {
      const response = await fetch(`/binaries/${item.binary.id}/delete`, { method: 'POST' });
      if (!response.ok) {
        setError(await readErrorMessage(response, '削除できませんでした。'));
        return;
      }
      setSelectedIds((prev) => {
        const next = new Set(prev);
        next.delete(item.binary.id);
        return next;
      });
      if (focusedNode === `${FILE_PREFIX}${item.binary.id}`) setFocusedNode(null);
      await revalidator.revalidate();
    } catch {
      setError('削除中に通信エラーが発生しました。');
    } finally {
      setBusy(false);
    }
  }

  function handleUploadInputChange(event: ChangeEvent<HTMLInputElement>): void {
    const files = Array.from(event.currentTarget.files ?? []);
    event.currentTarget.value = '';
    if (files.length > 0 && !busy) {
      uploadFiles(files, uploadTargetRef.current).catch(() => {});
    }
  }

  return (
    <Stack gap="lg">
      <input ref={uploadInputRef} type="file" multiple hidden onChange={handleUploadInputChange} />

      <Group justify="space-between" align="center" wrap="wrap">
        <Group gap="sm">
          <Title order={1} size="h2">
            バイナリ一覧
          </Title>
          <Badge variant="light" color="gray" size="lg">
            {items.length}
          </Badge>
          {unusedCount > 0 && (
            <Badge variant="light" color="orange" size="sm">
              未使用 {unusedCount}
            </Badge>
          )}
        </Group>
        <Button component={Link} to="/articles" variant="default" size="sm" leftSection={<ArrowLeft size={15} />}>
          記事一覧へ
        </Button>
      </Group>

      {error && (
        <Alert color="red" variant="light">
          {error}
        </Alert>
      )}

      <UploadDropzone
        targetFolder={currentUploadFolder}
        busy={busy}
        progress={uploadProgress}
        onFiles={(files, folder) => {
          uploadFiles(files, folder).catch(() => {});
        }}
      />

      {activeSelected.length > 0 && (
        <BulkActionBar
          selectedCount={activeSelected.length}
          deletableCount={deletableSelected.length}
          folders={folders}
          busy={busy}
          onClear={() => setSelectedIds(new Set())}
          onMove={(folder) => handleMoveFiles(activeSelected, folder)}
          onDelete={handleBulkDelete}
        />
      )}

      <Group gap="sm" wrap="wrap">
        <TextInput
          placeholder="ファイル名・フォルダ・MIME・ID・参照記事で絞り込み…"
          leftSection={<Search size={15} />}
          value={query}
          onChange={(event) => setQuery(event.currentTarget.value)}
          style={{ flex: 1, minWidth: 200 }}
        />
        <SegmentedControl
          size="xs"
          value={usageFilter}
          onChange={(value) => setUsageFilter(value as UsageFilter)}
          data={[
            { label: 'すべて', value: 'all' },
            { label: '参照あり', value: 'used' },
            { label: '参照なし', value: 'unused' },
          ]}
        />
      </Group>

      <div className="binaries-grid">
        <Paper
          withBorder
          radius="md"
          shadow="xs"
          style={{ overflow: 'hidden' }}
          onContextMenu={(event) => {
            event.preventDefault();
            setMenu({ x: event.clientX, y: event.clientY, folder: '', item: null, isFolderTarget: true });
          }}
        >
          <Group px="sm" py="xs" justify="space-between">
            <Checkbox
              size="xs"
              checked={allFilteredSelected}
              indeterminate={someFilteredSelected}
              onChange={toggleSelectAll}
              label={`すべて選択 (${filtered.length})`}
            />
            <Tooltip label="新しいフォルダ">
              <ActionIcon
                size="sm"
                variant="subtle"
                color="gray"
                aria-label="新しいフォルダ"
                onClick={() => setCreatingFolderPrefix('')}
              >
                <FolderPlus size={15} />
              </ActionIcon>
            </Tooltip>
          </Group>
          <Divider />

          <div className="ide-sidebar-tree" style={{ padding: 8 }}>
            {creatingFolderPrefix !== null && (
              <Group gap={6} px={6} py={4}>
                <FolderPlus size={14} />
                <InlineInput
                  initialValue={creatingFolderPrefix}
                  placeholder="例: photos/2026"
                  ariaLabel="新しいフォルダ名"
                  onCommit={(value) => {
                    const cleaned = value.trim().replace(/^\/+|\/+$/g, '');
                    setCreatingFolderPrefix(null);
                    if (!cleaned) return;
                    setExtraFolders((prev) => (prev.includes(cleaned) ? prev : [...prev, cleaned]));
                    setFocusedNode(`${DIR_PREFIX}${cleaned}/`);
                  }}
                  onCancel={() => setCreatingFolderPrefix(null)}
                />
              </Group>
            )}

            <Tree
              data={treeData}
              tree={tree}
              levelOffset={18}
              withLines
              onKeyDown={(event) => {
                if (event.key === 'F2' && focusedNode && focusedNode !== ROOT_NODE_VALUE && !renamingNode) {
                  event.preventDefault();
                  setRenamingNode(focusedNode);
                }
              }}
              allowDrop={({ draggedNode, targetNode, position }) =>
                resolveBinaryDrop(draggedNode, targetNode, position, (id) => itemById.get(id)?.folder) !== null
              }
              onDragDrop={({ draggedNode, targetNode, position }) => {
                const action = resolveBinaryDrop(draggedNode, targetNode, position, (id) => itemById.get(id)?.folder);
                if (!action || busy) return;
                if (action.kind === 'move-file') {
                  const ids = selectedIds.has(action.id) ? activeSelected : [action.id];
                  handleMoveFiles(ids, action.targetFolder).catch(() => {});
                } else {
                  handleMoveFolder(action.from, action.to).catch(() => {});
                }
              }}
              renderNode={(payload) => (
                <BinaryTreeNode
                  payload={payload}
                  itemById={itemById}
                  focusedNode={focusedNode}
                  selectedIds={selectedIds}
                  renamingNode={renamingNode}
                  busy={busy}
                  onFocusNode={setFocusedNode}
                  onToggleSelect={toggleSelect}
                  onOpenMenu={(event, folder, item, isFolderTarget) => {
                    event.preventDefault();
                    event.stopPropagation();
                    setMenu({ x: event.clientX, y: event.clientY, folder, item, isFolderTarget });
                  }}
                  onRenameFileCommit={(item, nextPath) => {
                    handleRenameFile(item, nextPath).catch(() => {});
                  }}
                  onRenameFolderCommit={(from, nextFolder) => {
                    handleMoveFolder(from, nextFolder).catch(() => {});
                  }}
                  onRenameCancel={() => setRenamingNode(null)}
                  onDropOsFiles={(files, folder) => {
                    uploadFiles(files, folder).catch(() => {});
                  }}
                />
              )}
            />
          </div>
        </Paper>

        <BinaryInspector
          item={focusedItem}
          busy={busy}
          onStartRename={(item) => setRenamingNode(`${FILE_PREFIX}${item.binary.id}`)}
          onDelete={handleDelete}
        />
      </div>

      <BinaryContextMenu
        state={menu}
        onClose={() => setMenu(null)}
        onRenameFile={(item) => setRenamingNode(`${FILE_PREFIX}${item.binary.id}`)}
        onRenameFolder={(folder) => setRenamingNode(`${DIR_PREFIX}${folder}/`)}
        onCreateFolder={(parent) => setCreatingFolderPrefix(parent ? `${parent}/` : '')}
        onUploadToFolder={(folder) => {
          uploadTargetRef.current = folder;
          uploadInputRef.current?.click();
        }}
        onDeleteFile={(item) => {
          handleDelete(item).catch(() => {});
        }}
      />
    </Stack>
  );
}
