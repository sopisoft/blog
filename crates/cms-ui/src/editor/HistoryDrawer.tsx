'use client';

import { Badge, Button, Divider, Drawer, Group, Stack, Text } from '@mantine/core';
import type { JSX } from 'react';
import { Link } from 'react-router';
import { useEditor } from './EditorContext';

export function HistoryDrawer(): JSX.Element {
  const { historyOpen, setHistoryOpen, base, view } = useEditor();

  return (
    <Drawer
      opened={historyOpen}
      onClose={() => setHistoryOpen(false)}
      title="編集履歴"
      position="right"
      size="md"
      data-history
    >
      <Stack gap="xs">
        {view.history.length === 0 ? (
          <Text size="sm" c="dimmed">
            履歴はまだありません。
          </Text>
        ) : (
          view.history.map((entry, index) => (
            <div key={entry.id}>
              {index > 0 && <Divider my="xs" />}
              <Group justify="space-between" wrap="wrap">
                <Stack gap={2}>
                  <Badge size="xs" variant="light">
                    {entry.action}
                  </Badge>
                  <Text size="xs" c="dimmed">
                    <time dateTime={entry.date}>{entry.date}</time>
                  </Text>
                </Stack>
                <Button component={Link} to={`${base}/history/${entry.id}`} size="xs" variant="light">
                  内容を確認
                </Button>
              </Group>
            </div>
          ))
        )}
      </Stack>
    </Drawer>
  );
}
