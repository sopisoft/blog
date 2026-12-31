'use client';

import { Alert, Button, Code, Stack, Text, Textarea } from '@mantine/core';
import AlertTriangle from 'lucide-react/icons/alert-triangle';
import type { JSX } from 'react';
import { Link } from 'react-router';

export function ConflictPage({
  slug,
  title,
  source,
  urlSlug,
}: {
  slug: string;
  title: string;
  source: string;
  urlSlug: string | null;
}): JSX.Element {
  return (
    <Stack gap="md">
      <Alert color="orange" icon={<AlertTriangle size={18} />} title="別の編集が保存されています">
        入力内容をコピーしてから、記事を開き直してください。
      </Alert>
      <Text fw={600}>{title}</Text>
      {urlSlug && (
        <div>
          <Code>/posts/{urlSlug}</Code>
        </div>
      )}
      <Textarea
        readOnly
        value={source}
        minRows={16}
        autosize
        styles={{ input: { fontFamily: 'var(--mantine-font-family-monospace)' } }}
      />
      <Button component={Link} to={`/articles/${slug}`} variant="default" w="fit-content">
        保存済みの記事を開く
      </Button>
    </Stack>
  );
}
