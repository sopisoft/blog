'use client';

import { ActionIcon, Badge, Button, Group, SegmentedControl, TextInput, Tooltip } from '@mantine/core';
import ArrowLeft from 'lucide-react/icons/arrow-left';
import Globe from 'lucide-react/icons/globe';
import History from 'lucide-react/icons/history';
import PanelLeft from 'lucide-react/icons/panel-left';
import Save from 'lucide-react/icons/save';
import type { JSX } from 'react';
import { Link } from 'react-router';
import { statusColor } from '../pages/status';
import { type EditorLayout, useEditor } from './EditorContext';
import { lspBadge } from './helpers';
import { PublishSettingsPopover } from './PublishSettingsPopover';

export function EditorToolbar(): JSX.Element {
  const {
    formRef,
    base,
    view,
    displayStatus,
    title,
    setTitle,
    urlSlug,
    description,
    tags,
    source,
    dirty,
    busy,
    pendingAction,
    lspStatus,
    sidebarOpen,
    toggleSidebar,
    layout,
    setLayout,
    setHistoryOpen,
    submit,
  } = useEditor();

  const lsp = lspBadge(lspStatus);

  return (
    <form ref={formRef} method="post" action={base} onSubmit={submit} className="ide-toolbar">
      <input type="hidden" name="revision" value={view.revision} />
      <input type="hidden" name="title" value={title} />
      <input type="hidden" name="url_slug" value={urlSlug} />
      <input type="hidden" name="description" value={description} />
      <input type="hidden" name="tags" value={tags.join(',')} />
      <input type="hidden" name="source" value={source} />

      <Group gap="xs" wrap="nowrap" style={{ flex: 1, minWidth: 0 }}>
        <Tooltip label="記事一覧へ戻る">
          <ActionIcon component={Link} to="/" variant="subtle" color="gray" aria-label="記事一覧">
            <ArrowLeft size={17} />
          </ActionIcon>
        </Tooltip>
        <Tooltip label={sidebarOpen ? 'ファイルツリーを隠す' : 'ファイルツリーを表示'}>
          <ActionIcon
            variant={sidebarOpen ? 'light' : 'subtle'}
            color="gray"
            aria-label="ファイルツリー切替"
            onClick={toggleSidebar}
          >
            <PanelLeft size={17} />
          </ActionIcon>
        </Tooltip>

        <TextInput
          aria-label="タイトル"
          value={title}
          onChange={(event) => setTitle(event.currentTarget.value)}
          required
          maxLength={160}
          readOnly={busy}
          size="sm"
          variant="filled"
          styles={{ input: { fontWeight: 600 } }}
          style={{ flex: 1, maxWidth: 320, minWidth: 120 }}
        />

        <Badge color={statusColor(displayStatus)} variant="light" size="sm" data-publication-state>
          {displayStatus}
        </Badge>
        {dirty && (
          <Badge color="yellow" variant="dot" size="sm" data-editor-dirty-text role="status">
            未保存
          </Badge>
        )}
        <Badge color={lsp.color} variant="dot" size="sm" data-lsp-status={lspStatus}>
          {lsp.label}
        </Badge>
      </Group>

      <Group gap="xs" wrap="nowrap">
        <SegmentedControl
          size="xs"
          value={layout}
          onChange={(value) => setLayout(value as EditorLayout)}
          data={[
            { label: '分割', value: 'split' },
            { label: '編集', value: 'editor' },
            { label: 'プレビュー', value: 'preview' },
          ]}
        />
        <PublishSettingsPopover />
        <Tooltip label="編集履歴">
          <ActionIcon
            variant="default"
            size="md"
            aria-label="履歴"
            data-open-history
            onClick={() => setHistoryOpen(true)}
          >
            <History size={16} />
          </ActionIcon>
        </Tooltip>
        <Button
          type="submit"
          name="action"
          value="save"
          size="xs"
          variant="default"
          leftSection={<Save size={15} />}
          loading={pendingAction === 'save'}
          disabled={busy}
        >
          下書き保存
        </Button>
        <Button
          type="submit"
          name="action"
          value="publish"
          size="xs"
          leftSection={<Globe size={15} />}
          loading={pendingAction === 'publish'}
          disabled={busy || view.pending}
        >
          公開
        </Button>
      </Group>
    </form>
  );
}
