'use client';

import { Button, Group, Paper, Text } from '@mantine/core';
import Upload from 'lucide-react/icons/upload';
import { type ChangeEvent, type DragEvent, type JSX, useRef, useState } from 'react';

export function UploadDropzone({
  targetFolder,
  busy,
  progress,
  onFiles,
}: {
  targetFolder: string;
  busy: boolean;
  progress: string | null;
  onFiles: (files: File[], folder: string) => void;
}): JSX.Element {
  const [dragging, setDragging] = useState(false);
  const depthRef = useRef(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  function handleDragEnter(event: DragEvent<HTMLDivElement>): void {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    depthRef.current += 1;
    setDragging(true);
  }

  function handleDragOver(event: DragEvent<HTMLDivElement>): void {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = 'copy';
  }

  function handleDragLeave(event: DragEvent<HTMLDivElement>): void {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    depthRef.current = Math.max(0, depthRef.current - 1);
    if (depthRef.current === 0) setDragging(false);
  }

  function handleDrop(event: DragEvent<HTMLDivElement>): void {
    event.preventDefault();
    depthRef.current = 0;
    setDragging(false);
    if (busy) return;
    const files = Array.from(event.dataTransfer.files);
    if (files.length > 0) {
      onFiles(files, targetFolder);
    }
  }

  function handleChange(event: ChangeEvent<HTMLInputElement>): void {
    const files = Array.from(event.currentTarget.files ?? []);
    event.currentTarget.value = '';
    if (files.length > 0 && !busy) {
      onFiles(files, targetFolder);
    }
  }

  return (
    <Paper
      withBorder
      px="md"
      py="sm"
      radius="md"
      onDragEnter={handleDragEnter}
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
      style={{
        borderStyle: 'dashed',
        borderColor: dragging ? 'var(--mantine-color-indigo-5)' : undefined,
        backgroundColor: dragging ? 'var(--mantine-color-indigo-light)' : undefined,
      }}
    >
      <input ref={inputRef} type="file" multiple hidden onChange={handleChange} />
      <Group justify="space-between" align="center" wrap="wrap" gap="sm">
        <Text size="xs" c={dragging ? 'indigo' : 'dimmed'}>
          {progress ?? `アップロード先: ${targetFolder === '' ? 'ルート' : targetFolder}`}
        </Text>
        <Button
          size="xs"
          variant="light"
          leftSection={<Upload size={14} />}
          loading={busy}
          onClick={() => inputRef.current?.click()}
        >
          アップロード
        </Button>
      </Group>
    </Paper>
  );
}
