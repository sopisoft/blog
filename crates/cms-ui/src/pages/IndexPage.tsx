'use client';

import {
  ActionIcon,
  Alert,
  Anchor,
  Badge,
  Button,
  CopyButton,
  Divider,
  Group,
  Paper,
  Stack,
  Text,
  TextInput,
  Title,
  Tooltip,
} from '@mantine/core';
import AlertTriangle from 'lucide-react/icons/alert-triangle';
import Check from 'lucide-react/icons/check';
import Copy from 'lucide-react/icons/copy';
import Files from 'lucide-react/icons/files';
import KeyRound from 'lucide-react/icons/key-round';
import LogOut from 'lucide-react/icons/log-out';
import Pencil from 'lucide-react/icons/pencil';
import Plus from 'lucide-react/icons/plus';
import RefreshCw from 'lucide-react/icons/refresh-cw';
import Search from 'lucide-react/icons/search';
import { type JSX, useDeferredValue, useState } from 'react';
import { Form, Link, useNavigation } from 'react-router';
import { statusColor } from './status';

export function IndexPage({
  articles,
  pending,
}: {
  articles: [string, { title: string; url_slug?: string | null }, string][];
  pending: boolean;
}): JSX.Element {
  const [query, setQuery] = useState('');
  const navigation = useNavigation();
  const creating = navigation.state === 'submitting' && navigation.formAction === '/articles';
  const deferredQuery = useDeferredValue(query);
  const normalized = deferredQuery.trim().toLocaleLowerCase();
  const filtered = articles.filter(
    ([id, meta]) =>
      id.toLocaleLowerCase().includes(normalized) ||
      meta.title.toLocaleLowerCase().includes(normalized) ||
      (meta.url_slug ?? '').toLocaleLowerCase().includes(normalized)
  );

  return (
    <Stack gap="lg">
      <Group justify="space-between" align="center" wrap="wrap">
        <Group gap="sm">
          <Title order={1} size="h2">
            記事
          </Title>
          <Badge variant="light" color="gray" size="lg">
            {articles.length}
          </Badge>
        </Group>
        <Group gap="xs">
          <Button component={Link} to="/binaries" variant="default" size="sm" leftSection={<Files size={15} />}>
            バイナリ一覧
          </Button>
          <Button component={Link} to="/auth/keys" variant="default" size="sm" leftSection={<KeyRound size={15} />}>
            パスキーを管理
          </Button>
          <form method="post" action="/auth/logout">
            <Button type="submit" variant="subtle" color="gray" size="sm" leftSection={<LogOut size={15} />}>
              ログアウト
            </Button>
          </form>
        </Group>
      </Group>

      {pending && (
        <Alert color="orange" icon={<AlertTriangle size={18} />} title="公開内容の反映が保留中です">
          <form method="post" action="/sync">
            <Button type="submit" color="orange" size="xs" mt="xs" leftSection={<RefreshCw size={14} />}>
              反映を再試行
            </Button>
          </form>
        </Alert>
      )}

      <Paper withBorder p="md" radius="md" shadow="xs">
        <Form method="post" action="/articles">
          <Group align="flex-end" wrap="wrap">
            <TextInput
              name="title"
              label="新しい記事を作成"
              placeholder="記事タイトル（省略可）"
              maxLength={160}
              style={{ flex: 1, minWidth: 220 }}
            />
            <Button type="submit" loading={creating} leftSection={<Plus size={16} />}>
              新規記事
            </Button>
          </Group>
        </Form>
      </Paper>

      <Stack gap="sm">
        {articles.length > 0 && (
          <TextInput
            placeholder="タイトル・URL・ID で絞り込み…"
            leftSection={<Search size={15} />}
            value={query}
            onChange={(event) => setQuery(event.currentTarget.value)}
          />
        )}

        <Paper withBorder radius="md" shadow="xs" style={{ overflow: 'hidden' }}>
          {filtered.length === 0 ? (
            <Text c="dimmed" p="xl" ta="center" size="sm">
              {articles.length === 0
                ? '記事はまだありません。上のフォームから作成してください。'
                : '一致する記事がありません。'}
            </Text>
          ) : (
            <Stack gap={0}>
              {filtered.map(([id, metadata, status], index) => {
                const publicSlug = metadata.url_slug ?? id;
                return (
                  <div key={id}>
                    {index > 0 && <Divider />}
                    <Group
                      justify="space-between"
                      align="center"
                      px="md"
                      py="sm"
                      wrap="wrap"
                      className="cms-article-row"
                    >
                      <Stack gap={2} style={{ minWidth: 0, flex: 1 }}>
                        <Anchor component={Link} to={`/articles/${id}`} fw={600} size="sm" truncate>
                          {metadata.title}
                        </Anchor>
                        <Group gap="xs" wrap="wrap">
                          <Text size="xs" c="dimmed" ff="monospace">
                            /posts/{publicSlug}
                          </Text>
                          <Group gap={4} wrap="nowrap">
                            <Text size="xs" c="dimmed" ff="monospace">
                              ID: {id}
                            </Text>
                            <CopyButton value={id} timeout={1500}>
                              {({ copied, copy }) => (
                                <Tooltip label={copied ? 'コピーしました' : 'ID をコピー'} withArrow>
                                  <ActionIcon
                                    variant="subtle"
                                    color={copied ? 'teal' : 'gray'}
                                    size="xs"
                                    aria-label="記事 ID をコピー"
                                    data-copy-id={id}
                                    onClick={copy}
                                  >
                                    {copied ? <Check size={12} /> : <Copy size={12} />}
                                  </ActionIcon>
                                </Tooltip>
                              )}
                            </CopyButton>
                          </Group>
                        </Group>
                      </Stack>
                      <Group gap="sm">
                        <Badge color={statusColor(status)} variant="light">
                          {status}
                        </Badge>
                        <Button
                          component={Link}
                          to={`/articles/${id}`}
                          variant="light"
                          size="xs"
                          leftSection={<Pencil size={14} />}
                        >
                          編集
                        </Button>
                      </Group>
                    </Group>
                  </div>
                );
              })}
            </Stack>
          )}
        </Paper>
      </Stack>
    </Stack>
  );
}
