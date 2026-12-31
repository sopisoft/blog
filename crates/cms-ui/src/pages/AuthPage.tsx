'use client';

import { Alert, Button, Divider, Group, Paper, PasswordInput, Stack, Text, TextInput, Title } from '@mantine/core';
import KeyRound from 'lucide-react/icons/key-round';
import Trash2 from 'lucide-react/icons/trash-2';
import { type JSX, useActionState, useSyncExternalStore } from 'react';
import { useConfirm } from '../components/ConfirmProvider';
import type { AuthData } from '../types';

type AuthOptionsResponse = {
  publicKey?: PublicKeyCredentialCreationOptionsJSON & PublicKeyCredentialRequestOptionsJSON;
};

async function request(
  mode: string,
  step: string,
  body: unknown,
  secret?: string
): Promise<AuthOptionsResponse | undefined> {
  const headers: Record<string, string> = { 'Content-Type': 'application/json' };
  if (secret) headers['X-CMS-Enrollment'] = secret;
  const response = await fetch(`/auth/${mode}/${step}`, {
    method: 'POST',
    headers,
    body: JSON.stringify(body),
  });
  if (!response.ok) throw new Error('認証できませんでした。パスキーを確認して、画面を開き直してください。');
  if (response.status !== 204) {
    return (await response.json()) as AuthOptionsResponse;
  }
  return undefined;
}

const emptySubscribe = (): (() => void) => () => {};

export function AuthPage({ data }: { data: AuthData }): JSX.Element {
  const confirmDialog = useConfirm();
  const ready = useSyncExternalStore(
    emptySubscribe,
    () => true,
    () => false
  );

  const [status, submitAction, isPending] = useActionState(
    async (_prev: string, formData: FormData): Promise<string> => {
      if (!data.mode) return '';
      if (
        typeof globalThis.PublicKeyCredential?.parseCreationOptionsFromJSON !== 'function' ||
        typeof globalThis.PublicKeyCredential?.parseRequestOptionsFromJSON !== 'function'
      ) {
        return 'パスキーに対応したブラウザで開いてください。';
      }
      try {
        const rawSecret = formData.get('secret');
        const secret = typeof rawSecret === 'string' ? rawSecret.trim() : '';
        const options = await request(data.mode, 'start', { label: formData.get('label') }, secret);
        if (!options?.publicKey) return '認証オプションを取得できませんでした。';
        const credential =
          data.mode === 'register'
            ? await navigator.credentials.create({
                publicKey: PublicKeyCredential.parseCreationOptionsFromJSON(options.publicKey),
              })
            : await navigator.credentials.get({
                publicKey: PublicKeyCredential.parseRequestOptionsFromJSON(options.publicKey),
              });
        if (!(credential instanceof PublicKeyCredential)) return 'パスキーの操作がキャンセルされました。';
        await request(data.mode, 'finish', credential.toJSON(), secret);
        location.replace(data.next ?? '/');
        return '';
      } catch (error) {
        if (error instanceof Error && error.name === 'NotAllowedError') {
          return 'パスキーの操作がキャンセルされたか、有効期限が切れました。';
        }
        return error instanceof Error ? error.message : '認証できませんでした。';
      }
    },
    ''
  );

  return (
    <Stack gap="lg" maw={480} mx="auto" py="md">
      <Group gap="sm">
        <KeyRound size={24} />
        <Title order={1} size="h2">
          {data.title}
        </Title>
      </Group>

      {data.keys && (
        <Paper withBorder radius="md" shadow="xs">
          <Stack gap={0}>
            {data.keys.map((key, index) => (
              <div key={key.id}>
                {index > 0 && <Divider />}
                <Group justify="space-between" px="md" py="sm">
                  <Text size="sm" fw={500}>
                    {key.label}
                  </Text>
                  {data.keys && data.keys.length > 1 && (
                    <form
                      method="post"
                      action={`/auth/keys/${key.id}/remove`}
                      onSubmit={(event) => {
                        event.preventDefault();
                        const target = event.currentTarget;
                        void confirmDialog({
                          title: 'パスキーを削除',
                          message: 'このパスキーを削除し、すべての端末をログアウトしますか？',
                          confirmLabel: '削除する',
                          color: 'red',
                        }).then((ok) => {
                          if (ok) target.submit();
                        });
                      }}
                    >
                      <Button type="submit" color="red" variant="light" size="xs" leftSection={<Trash2 size={14} />}>
                        削除
                      </Button>
                    </form>
                  )}
                </Group>
              </div>
            ))}
          </Stack>
        </Paper>
      )}

      {data.mode && (
        <Paper withBorder p="lg" radius="md" shadow="xs">
          <form id="passkey" data-mode={data.mode} action={submitAction}>
            <Stack gap="md">
              {data.needsSecret && (
                <PasswordInput
                  name="secret"
                  label="初期設定シークレット"
                  description="CMS_ENROLLMENT_SECRET に設定した値を入力してください"
                  required
                  autoComplete="off"
                />
              )}
              {data.keys && (
                <TextInput name="label" label="名前（任意）" maxLength={80} placeholder="例：予備のセキュリティキー" />
              )}
              <Button
                type="submit"
                disabled={!ready || isPending}
                loading={isPending}
                leftSection={<KeyRound size={16} />}
              >
                {data.label}
              </Button>
            </Stack>
          </form>
        </Paper>
      )}

      {status && (
        <Alert id="auth-status" role="status" color="red" variant="light">
          {status}
        </Alert>
      )}

      {data.mode && (
        <noscript>
          <Text size="sm" c="dimmed">
            パスキー認証には JavaScript が必要です。
          </Text>
        </noscript>
      )}
    </Stack>
  );
}
