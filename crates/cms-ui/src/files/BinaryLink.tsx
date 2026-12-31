'use client';

import { Anchor } from '@mantine/core';
import type { JSX } from 'react';
import type { Binary } from '../types';

export function BinaryLink({ file }: { file: Binary }): JSX.Element {
  return (
    <Anchor
      href={`/media/${file.id}`}
      target="_blank"
      rel="noopener"
      download={file.mime.startsWith('image/') ? undefined : file.name}
      size="sm"
      fw={500}
      style={{ overflowWrap: 'anywhere' }}
    >
      {file.name}
    </Anchor>
  );
}
