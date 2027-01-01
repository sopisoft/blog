'use client';

import { Badge, Button, Group, Paper, TextInput } from '@mantine/core';
import FolderInput from 'lucide-react/icons/folder-input';
import Trash2 from 'lucide-react/icons/trash-2';
import X from 'lucide-react/icons/x';
import { type JSX, type SyntheticEvent, useState } from 'react';

export function BulkActionBar({
  selectedCount,
  deletableCount,
  folders,
  busy,
  onClear,
  onMove,
  onDelete,
}: {
  selectedCount: number;
  deletableCount: number;
  folders: string[];
  busy: boolean;
  onClear: () => void;
  onMove: (folder: string) => Promise<void>;
  onDelete: () => Promise<void>;
}): JSX.Element {
  const [targetFolder, setTargetFolder] = useState('');

  async function submitMove(event: SyntheticEvent<HTMLFormElement>): Promise<void> {
    event.preventDefault();
    await onMove(targetFolder.trim());
    setTargetFolder('');
  }

  return (
    <Paper withBorder p="sm" radius="md" shadow="xs" bg="var(--mantine-color-indigo-light)">
      <Group justify="space-between" align="center" wrap="wrap" gap="sm">
        <Group gap="xs">
          <Badge color="indigo" variant="filled">
            {selectedCount}件選択中
          </Badge>
          <Button
            size="xs"
            variant="subtle"
            color="gray"
            leftSection={<X size={13} />}
            disabled={busy}
            onClick={onClear}
          >
            選択解除
          </Button>
        </Group>

        <Group gap="xs" wrap="wrap">
          <form onSubmit={submitMove}>
            <Group gap="xs" wrap="nowrap">
              <TextInput
                size="xs"
                list="cms-binary-folders"
                placeholder="移動先フォルダ（空でルート）"
                value={targetFolder}
                onChange={(event) => setTargetFolder(event.currentTarget.value)}
                disabled={busy}
                style={{ width: 220 }}
              />
              <datalist id="cms-binary-folders">
                {folders.map((folder) => (
                  <option key={folder} value={folder}>
                    {folder}
                  </option>
                ))}
              </datalist>
              <Button type="submit" size="xs" variant="light" leftSection={<FolderInput size={13} />} disabled={busy}>
                移動
              </Button>
            </Group>
          </form>

          <Button
            size="xs"
            color="red"
            variant="light"
            leftSection={<Trash2 size={13} />}
            disabled={busy || deletableCount === 0}
            onClick={() => {
              onDelete().catch(() => {});
            }}
          >
            未使用を削除 ({deletableCount})
          </Button>
        </Group>
      </Group>
    </Paper>
  );
}
