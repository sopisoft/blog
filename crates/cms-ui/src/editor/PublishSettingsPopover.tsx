'use client';

import {
  Badge,
  Button,
  CopyButton,
  Divider,
  Drawer,
  Group,
  Stack,
  TagsInput,
  Text,
  Textarea,
  TextInput,
} from '@mantine/core';
import Check from 'lucide-react/icons/check';
import Copy from 'lucide-react/icons/copy';
import GlobeLock from 'lucide-react/icons/globe-lock';
import SlidersHorizontal from 'lucide-react/icons/sliders-horizontal';
import { type JSX, useState } from 'react';
import { useEditor } from './EditorContext';
import { SLUG_PATTERN } from './helpers';

export function PublishSettingsPopover(): JSX.Element {
  const [opened, setOpened] = useState(false);
  const {
    base,
    view,
    urlSlug,
    setUrlSlug,
    description,
    setDescription,
    tags,
    setTags,
    dirty,
    busy,
    pendingAction,
    submit,
  } = useEditor();

  return (
    <>
      <Button
        variant="default"
        size="xs"
        leftSection={<SlidersHorizontal size={14} />}
        rightSection={
          tags.length > 0 ? (
            <Badge size="xs" variant="light" color="gray" circle>
              {tags.length}
            </Badge>
          ) : undefined
        }
        data-open-settings
        onClick={() => setOpened(true)}
      >
        記事設定
      </Button>

      <Drawer
        opened={opened}
        onClose={() => setOpened(false)}
        title="記事設定"
        position="right"
        size="md"
        data-article-settings
      >
        <Stack gap="md">
          <TextInput
            label="公開 URL"
            description={`/posts/${urlSlug}`}
            value={urlSlug}
            onChange={(event) => setUrlSlug(event.currentTarget.value)}
            required
            pattern={SLUG_PATTERN}
            maxLength={80}
            spellCheck={false}
            readOnly={busy}
          />

          <TagsInput
            label="タグ"
            description="short を付けるとショート一覧に表示されます（最大 10 件）"
            placeholder="Enter で追加"
            data={view.allTags ?? []}
            value={tags}
            onChange={setTags}
            maxTags={10}
            disabled={busy}
          />

          <Textarea
            label="概要（og:description）"
            description={`省略時は本文から自動生成されます（${description.length} / 200 文字）`}
            placeholder="SNS シェアや検索結果に表示される概要"
            value={description}
            onChange={(event) => setDescription(event.currentTarget.value)}
            maxLength={200}
            autosize
            minRows={3}
            maxRows={5}
            readOnly={busy}
          />

          <Divider />

          <Stack gap={6}>
            <Text size="sm" fw={500}>
              サイト内リンク
            </Text>
            <Group justify="space-between" gap="xs" wrap="nowrap">
              <Text size="xs" c="dimmed" ff="monospace" truncate>
                #post(&quot;{view.slug}&quot;)
              </Text>
              <CopyButton value={`#post("${view.slug}")`}>
                {({ copied, copy }) => (
                  <Button
                    size="compact-xs"
                    variant="light"
                    color={copied ? 'teal' : 'gray'}
                    leftSection={copied ? <Check size={12} /> : <Copy size={12} />}
                    onClick={copy}
                    style={{ flexShrink: 0 }}
                  >
                    {copied ? 'コピー済み' : 'コピー'}
                  </Button>
                )}
              </CopyButton>
            </Group>
          </Stack>

          {view.publishedRevision && !view.pending && (
            <>
              <Divider />
              <Stack gap="xs">
                <Text size="sm" fw={500}>
                  公開の管理
                </Text>
                <form method="post" action={`${base}/unpublish`} onSubmit={submit}>
                  <input type="hidden" name="revision" value={view.revision} />
                  <input type="hidden" name="published_revision" value={view.publishedRevision} />
                  <Button
                    type="submit"
                    color="red"
                    variant="light"
                    size="sm"
                    fullWidth
                    leftSection={<GlobeLock size={15} />}
                    data-saved-only
                    loading={pendingAction === 'unpublish'}
                    disabled={dirty || busy}
                  >
                    非公開にする
                  </Button>
                </form>
              </Stack>
            </>
          )}
        </Stack>
      </Drawer>
    </>
  );
}
