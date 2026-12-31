'use client';

import {
  Alert,
  Anchor,
  Badge,
  Button,
  Code,
  Group,
  Paper,
  SegmentedControl,
  Skeleton,
  Stack,
  Text,
  Textarea,
  Title,
} from '@mantine/core';
import ArrowLeft from 'lucide-react/icons/arrow-left';
import { type JSX, lazy, Suspense, useState } from 'react';
import { Link } from 'react-router';
import type { Binary, HistoryEntry, HistorySnapshot } from '../types';

const TypstDiffViewer = lazy(async () => ({
  default: (await import('../monaco/TypstDiffViewer')).TypstDiffViewer,
}));

type DiffMode = 'current' | 'previous' | 'full';

export function HistoryPage({
  slug,
  revision,
  title,
  urlSlug,
  source,
  entry,
  media,
  current,
  previous,
}: {
  slug: string;
  revision: string;
  title: string;
  urlSlug: string;
  source: string;
  entry: HistoryEntry;
  media: Binary[];
  current: HistorySnapshot;
  previous: HistorySnapshot | null;
}): JSX.Element {
  const [mode, setMode] = useState<DiffMode>(previous ? 'previous' : 'current');

  const compareLabel =
    mode === 'previous' && previous
      ? `左: 直前の版 (${previous.entry?.action ?? '履歴'}) → 右: この版 (${entry.action})`
      : `左: この版 (${entry.action}) → 右: 現在の下書き`;
  const diffOriginal = mode === 'previous' && previous ? previous.source : source;
  const diffModified = mode === 'previous' && previous ? source : current.source;
  const hasSourceDiff = diffOriginal !== diffModified;

  const metaChanges: string[] = [];
  if (mode === 'previous' && previous) {
    if (previous.title !== title) metaChanges.push(`タイトル: 「${previous.title}」→「${title}」`);
    if (previous.urlSlug !== urlSlug) metaChanges.push(`URL: /posts/${previous.urlSlug} → /posts/${urlSlug}`);
  } else if (mode === 'current') {
    if (title !== current.title) metaChanges.push(`タイトル: 「${title}」→「${current.title}」`);
    if (urlSlug !== current.urlSlug) metaChanges.push(`URL: /posts/${urlSlug} → /posts/${current.urlSlug}`);
  }

  return (
    <Stack gap="md">
      <Anchor component={Link} to={`/articles/${slug}`} size="sm">
        <Group gap={4}>
          <ArrowLeft size={14} />
          <span>編集に戻る</span>
        </Group>
      </Anchor>
      <Title order={1} size="h2">
        {title}
      </Title>
      <Group justify="space-between" wrap="wrap" gap="xs">
        <Group gap="xs">
          <Code>/posts/{urlSlug}</Code>
          <Badge variant="light">{entry.action}</Badge>
          <Text size="sm" c="dimmed">
            <time dateTime={entry.date}>{entry.date}</time>
          </Text>
        </Group>
        <SegmentedControl
          size="xs"
          value={mode}
          onChange={(value) => setMode(value as DiffMode)}
          data={[
            ...(previous ? [{ label: '直前の版との差分', value: 'previous' }] : []),
            { label: '現在の下書きとの差分', value: 'current' },
            { label: '全文', value: 'full' },
          ]}
        />
      </Group>

      {mode === 'full' ? (
        <Textarea
          label="Typst 原稿"
          readOnly
          value={source}
          minRows={16}
          autosize
          styles={{ input: { fontFamily: 'var(--mantine-font-family-monospace)' } }}
        />
      ) : (
        <Stack gap="xs">
          <Group justify="space-between" wrap="wrap" gap="xs">
            <Text size="xs" c="dimmed">
              {compareLabel}
            </Text>
            {!hasSourceDiff && (
              <Badge size="xs" variant="light" color="gray">
                本文の差分なし
              </Badge>
            )}
          </Group>
          {metaChanges.length > 0 && (
            <Alert color="blue" variant="light" py="xs">
              <Stack gap={2}>
                {metaChanges.map((line) => (
                  <Text key={line} size="xs">
                    {line}
                  </Text>
                ))}
              </Stack>
            </Alert>
          )}
          <Suspense fallback={<Skeleton h={480} radius="md" />}>
            <TypstDiffViewer original={diffOriginal} modified={diffModified} />
          </Suspense>
        </Stack>
      )}

      {media.length > 0 && (
        <Paper withBorder p="md" radius="md">
          <Title order={2} size="h5" mb="xs">
            添付ファイル
          </Title>
          <Stack gap="xs">
            {media.map((file) => (
              <Anchor key={file.id} href={`/media/${file.id}`} target="_blank" rel="noopener" size="sm">
                {file.name}
              </Anchor>
            ))}
          </Stack>
        </Paper>
      )}

      <Alert color="indigo" variant="light">
        <Stack gap="xs">
          <Text size="sm">復元すると、この版が新しい下書きになります。</Text>
          <form method="post" action={`/articles/${slug}/restore`}>
            <input type="hidden" name="revision" value={revision} />
            <input type="hidden" name="commit" value={entry.id} />
            <Button type="submit" size="sm">
              この版を下書きに復元
            </Button>
          </form>
        </Stack>
      </Alert>
    </Stack>
  );
}
