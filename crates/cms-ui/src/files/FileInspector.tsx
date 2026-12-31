'use client';

import { Button, Group, Image, Stack } from '@mantine/core';
import type { JSX } from 'react';
import type { Binary } from '../types';
import { BinaryLink } from './BinaryLink';

export function fileReference(file: Binary): string | null {
  if (file.mime.startsWith('image/')) return `#image(${JSON.stringify(file.path)}, alt: "")`;
  if (file.path.endsWith('.typ')) return null;
  if (file.path.endsWith('.bib')) return `#bibliography(${JSON.stringify(file.path)})`;
  return `#blog-file(${JSON.stringify(file.path)})`;
}

export function FileInspector({
  file,
  busy,
  onInsert,
  onStartRename,
  onDetach,
}: {
  file: Binary;
  busy: boolean;
  onInsert: (reference: string) => void;
  onStartRename: () => void;
  onDetach: () => void;
}): JSX.Element {
  const reference = fileReference(file);

  return (
    <Stack gap="xs" p="sm" className="ide-file-inspector" data-file-details={file.id} key={file.id}>
      {file.mime.startsWith('image/') && (
        <Image
          src={`/media/${file.id}`}
          alt={file.name}
          radius="sm"
          mah={100}
          fit="contain"
          bg="var(--mantine-color-body)"
        />
      )}
      <BinaryLink file={file} />
      {reference && (
        <Button
          type="button"
          size="xs"
          variant="light"
          data-insert={reference}
          disabled={busy}
          onClick={() => onInsert(reference)}
        >
          本文に参照を挿入
        </Button>
      )}
      <Group gap="xs" grow>
        <Button type="button" size="xs" variant="default" disabled={busy} onClick={onStartRename}>
          改名 / 移動
        </Button>
        <Button type="button" size="xs" color="red" variant="subtle" disabled={busy} onClick={onDetach}>
          参照解除
        </Button>
      </Group>
    </Stack>
  );
}
