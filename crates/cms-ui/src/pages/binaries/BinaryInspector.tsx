'use client';

import {
  ActionIcon,
  Anchor,
  Badge,
  Button,
  CopyButton,
  Divider,
  Group,
  Image,
  Paper,
  Stack,
  Text,
  Tooltip,
} from '@mantine/core';
import Check from 'lucide-react/icons/check';
import Copy from 'lucide-react/icons/copy';
import Folder from 'lucide-react/icons/folder';
import Pencil from 'lucide-react/icons/pencil';
import Trash2 from 'lucide-react/icons/trash-2';
import type { JSX } from 'react';
import { Link } from 'react-router';
import { BinaryLink } from '../../files/BinaryLink';
import type { BinaryItem } from '../../types';

function formatBytes(size: number | null): string | null {
  if (size === null) return null;
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KiB`;
  return `${(size / (1024 * 1024)).toFixed(1)} MiB`;
}

export function BinaryInspector({
  item,
  busy,
  onStartRename,
  onDelete,
}: {
  item: BinaryItem | null;
  busy: boolean;
  onStartRename: (item: BinaryItem) => void;
  onDelete: (item: BinaryItem) => Promise<void>;
}): JSX.Element {
  if (!item) {
    return (
      <Paper withBorder p="md" radius="md" shadow="xs">
        <Text size="xs" c="dimmed" ta="center" py="md">
          ファイル未選択
        </Text>
      </Paper>
    );
  }

  const { binary, folder, size, articles } = item;
  const usages = Object.entries(articles);
  const sizeLabel = formatBytes(size);

  return (
    <Paper withBorder p="md" radius="md" shadow="xs">
      <Stack gap="sm">
        {binary.mime.startsWith('image/') && (
          <Image
            src={`/media/${binary.id}`}
            alt={binary.name}
            mah={180}
            radius="sm"
            fit="contain"
            bg="var(--mantine-color-gray-light)"
          />
        )}

        <Stack gap={4}>
          <BinaryLink file={binary} />
          <Group gap="xs" wrap="wrap">
            <Badge size="xs" variant="outline" color="gray" leftSection={<Folder size={10} />}>
              {folder === '' ? 'ルート' : folder}
            </Badge>
            <Text size="xs" c="dimmed" ff="monospace">
              {binary.mime}
            </Text>
            {sizeLabel && (
              <Text size="xs" c="dimmed">
                {sizeLabel}
              </Text>
            )}
          </Group>
          <Group gap={4} wrap="nowrap">
            <Text size="xs" c="dimmed" ff="monospace" truncate>
              /media/{binary.id}
            </Text>
            <CopyButton value={`/media/${binary.id}`} timeout={1500}>
              {({ copied, copy }) => (
                <Tooltip label={copied ? 'コピーしました' : 'コピー'} withArrow>
                  <ActionIcon
                    variant="subtle"
                    color={copied ? 'teal' : 'gray'}
                    size="xs"
                    aria-label="メディア URL をコピー"
                    onClick={copy}
                  >
                    {copied ? <Check size={12} /> : <Copy size={12} />}
                  </ActionIcon>
                </Tooltip>
              )}
            </CopyButton>
          </Group>
        </Stack>

        <Group gap="xs">
          <Button
            size="xs"
            variant="light"
            leftSection={<Pencil size={13} />}
            disabled={busy}
            onClick={() => onStartRename(item)}
          >
            名前変更
          </Button>
          {usages.length === 0 && (
            <Button
              size="xs"
              color="red"
              variant="light"
              leftSection={<Trash2 size={13} />}
              disabled={busy}
              onClick={() => {
                onDelete(item).catch(() => {});
              }}
            >
              削除
            </Button>
          )}
        </Group>

        <Divider />

        <Stack gap={4}>
          <Text size="xs" fw={600} c="dimmed">
            参照記事 ({usages.length})
          </Text>
          {usages.length === 0 ? (
            <Text size="xs" c="dimmed">
              なし
            </Text>
          ) : (
            usages.map(([slug, usage]) => (
              <Stack key={slug} gap={0}>
                <Anchor component={Link} to={`/articles/${slug}`} size="xs" fw={500}>
                  {usage.title ?? slug}
                </Anchor>
                <Text size="xs" c="dimmed">
                  {[
                    usage.draft && `下書き ${usage.draft}`,
                    usage.published && `公開中 ${usage.published}`,
                    !usage.draft && !usage.published && usage.history && '履歴のみ',
                  ]
                    .filter(Boolean)
                    .join(' / ')}
                </Text>
              </Stack>
            ))
          )}
        </Stack>
      </Stack>
    </Paper>
  );
}
