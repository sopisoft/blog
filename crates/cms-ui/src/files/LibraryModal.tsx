'use client';

import { Badge, Button, Divider, Group, Image, Modal, Paper, Stack, Text, TextInput } from '@mantine/core';
import Search from 'lucide-react/icons/search';
import Trash2 from 'lucide-react/icons/trash-2';
import Upload from 'lucide-react/icons/upload';
import { type JSX, type ReactNode, useDeferredValue, useState } from 'react';
import type { Binary, LibraryData } from '../types';
import { BinaryLink } from './BinaryLink';
import type { Mutation } from './types';

export function LibraryModal({
  opened,
  onClose,
  base,
  data,
  files,
  busy,
  feedback,
  mutate,
}: {
  opened: boolean;
  onClose: () => void;
  base: string;
  data: LibraryData | null;
  files: Binary[];
  busy: boolean;
  feedback: ReactNode;
  mutate: Mutation;
}): JSX.Element {
  const [filter, setFilter] = useState('');
  const deferredFilter = useDeferredValue(filter);
  const query = deferredFilter.trim().toLocaleLowerCase();
  const items = data?.items.filter((item) => item.binary.name.toLocaleLowerCase().includes(query)) ?? [];

  return (
    <Modal opened={opened} onClose={onClose} title="バイナリ一覧" size="lg" data-library>
      <Stack gap="md">
        <TextInput
          type="search"
          placeholder="ファイル名で検索…"
          leftSection={<Search size={15} />}
          data-library-filter
          value={filter}
          onChange={(event) => setFilter(event.currentTarget.value)}
        />

        {feedback && (
          <Text size="sm" c="dimmed" role="status" data-library-feedback>
            {feedback}
          </Text>
        )}

        <Paper withBorder p="sm" radius="md">
          <form
            method="post"
            encType="multipart/form-data"
            data-library-upload
            action={`${base}/library/upload`}
            onSubmit={(event) => mutate(event, 'upload')}
          >
            <Group align="flex-end" wrap="wrap" gap="sm">
              <div style={{ flex: 1, minWidth: 200 }}>
                <Text component="label" size="xs" fw={600} display="block" mb={4}>
                  新しいファイルをアップロード
                </Text>
                <input type="file" name="file" required />
              </div>
              <Button type="submit" size="xs" leftSection={<Upload size={14} />} disabled={busy}>
                アップロード
              </Button>
            </Group>
          </form>
        </Paper>

        {data && items.length === 0 && (
          <Text size="sm" c="dimmed" ta="center" py="md">
            {query ? '一致するファイルがありません。' : '登録済みのファイルはありません。'}
          </Text>
        )}

        <Stack gap="sm" data-library-content>
          {items.map(({ binary, articles }) => {
            const usages = Object.entries(articles);
            const assigned = files.find((file) => file.id === binary.id);
            return (
              <Paper key={binary.id} withBorder p="sm" radius="md" data-binary-name={binary.name}>
                <Stack gap="xs">
                  <Group justify="space-between" wrap="wrap" gap="xs">
                    <Group gap="sm">
                      {binary.mime.startsWith('image/') && (
                        <Image src={`/media/${binary.id}`} alt={binary.name} w={36} h={36} radius="xs" fit="cover" />
                      )}
                      <BinaryLink file={binary} />
                    </Group>
                    {usages.length === 0 ? (
                      <Group gap="xs">
                        <Badge size="sm" color="gray" variant="light">
                          参照なし
                        </Badge>
                        <form
                          method="post"
                          action={`${base}/library/${binary.id}/delete`}
                          data-library-delete
                          onSubmit={(event) => mutate(event, 'delete', `「${binary.name}」を削除しますか？`)}
                        >
                          <Button
                            type="submit"
                            size="xs"
                            color="red"
                            variant="light"
                            leftSection={<Trash2 size={13} />}
                            disabled={busy}
                          >
                            削除
                          </Button>
                        </form>
                      </Group>
                    ) : (
                      <Badge size="sm" color="indigo" variant="light">
                        {usages.length}件の記事から参照
                      </Badge>
                    )}
                  </Group>

                  {usages.length > 0 && (
                    <Stack gap={2}>
                      {usages.map(([article, usage]) => (
                        <Text key={article} size="xs" c="dimmed">
                          {article}:{' '}
                          {[
                            usage.draft && `下書き ${usage.draft}`,
                            usage.published && `公開中 ${usage.published}`,
                            !usage.draft && !usage.published && usage.history && '履歴のみ',
                          ]
                            .filter(Boolean)
                            .join(' / ')}
                        </Text>
                      ))}
                    </Stack>
                  )}

                  <Divider />

                  {assigned ? (
                    <Text size="xs" c="teal">
                      {assigned.path} に追加済み
                    </Text>
                  ) : (
                    <form
                      method="post"
                      action={`${base}/library/${binary.id}/add`}
                      data-file-mutation
                      onSubmit={(event) => mutate(event, 'assign')}
                    >
                      <Group align="flex-end" gap="xs" wrap="wrap">
                        <TextInput
                          name="path"
                          label="この記事の仮想パス"
                          size="xs"
                          defaultValue={binary.suggestedPath}
                          maxLength={512}
                          required
                          spellCheck={false}
                          style={{ flex: 1, minWidth: 180 }}
                        />
                        <Button type="submit" size="xs" variant="light" disabled={busy}>
                          記事に追加
                        </Button>
                      </Group>
                    </form>
                  )}
                </Stack>
              </Paper>
            );
          })}
        </Stack>
      </Stack>
    </Modal>
  );
}
