'use client';

import { Button, Group, Modal, Stack, Text } from '@mantine/core';
import { createContext, type JSX, type ReactNode, use, useCallback, useRef, useState } from 'react';

export type ConfirmOptions = {
  title: string;
  message: string;
  confirmLabel?: string;
  cancelLabel?: string;
  color?: string;
};

type ConfirmFn = (options: ConfirmOptions) => Promise<boolean>;

const ConfirmContext = createContext<ConfirmFn | null>(null);

export function useConfirm(): ConfirmFn {
  const fn = use(ConfirmContext);
  if (!fn) throw new Error('useConfirm must be used inside ConfirmProvider');
  return fn;
}

export function ConfirmProvider({ children }: { children: ReactNode }): JSX.Element {
  const [options, setOptions] = useState<ConfirmOptions | null>(null);
  const resolverRef = useRef<((accepted: boolean) => void) | null>(null);

  const settle = useCallback((accepted: boolean) => {
    const resolve = resolverRef.current;
    resolverRef.current = null;
    setOptions(null);
    resolve?.(accepted);
  }, []);

  const confirmDialog = useCallback<ConfirmFn>((next) => {
    resolverRef.current?.(false);
    setOptions(next);
    return new Promise<boolean>((resolve) => {
      resolverRef.current = resolve;
    });
  }, []);

  return (
    <ConfirmContext value={confirmDialog}>
      {children}
      <Modal
        opened={options !== null}
        onClose={() => settle(false)}
        title={options?.title ?? '確認'}
        size="sm"
        centered
      >
        <Stack gap="md">
          <Text size="sm">{options?.message}</Text>
          <Group justify="flex-end" gap="xs">
            <Button variant="default" size="xs" onClick={() => settle(false)}>
              {options?.cancelLabel ?? 'キャンセル'}
            </Button>
            <Button color={options?.color ?? 'indigo'} size="xs" onClick={() => settle(true)}>
              {options?.confirmLabel ?? '実行'}
            </Button>
          </Group>
        </Stack>
      </Modal>
    </ConfirmContext>
  );
}
