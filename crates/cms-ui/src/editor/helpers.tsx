'use client';

import { Anchor } from '@mantine/core';
import type { JSX } from 'react';
import type { LspStatus } from '../lsp/types';

export const JSON_HEADERS = { Accept: 'application/json' };
export const SLUG_PATTERN = '[a-z0-9]+(-[a-z0-9]+)*';

export function SessionEnded(): JSX.Element {
  return (
    <>
      ログインの有効期限が切れました。
      <Anchor href="/auth" target="_blank" rel="noopener">
        別のタブでログイン
      </Anchor>
      してからお試しください。
    </>
  );
}

export function formParams(form: FormData): URLSearchParams {
  const values = new URLSearchParams();
  for (const [name, value] of form) if (typeof value === 'string') values.append(name, value);
  return values;
}

export function isSessionExpired(response: Response): boolean {
  return response.status === 401 || new URL(response.url).pathname === '/auth';
}

export type PostResult<T> = { ok: true; data: T } | { ok: false; expired: true } | { ok: false; message: string };

export async function postJson<T>(url: string, body: BodyInit, fallbackError: string): Promise<PostResult<T>> {
  const response = await fetch(url, { method: 'POST', headers: JSON_HEADERS, body });
  if (isSessionExpired(response)) return { ok: false, expired: true };
  if (!response.ok) {
    const payload = (await response.json().catch(() => null)) as { message?: string } | null;
    return { ok: false, message: payload?.message ?? fallbackError };
  }
  return { ok: true, data: (await response.json()) as T };
}

export function lspBadge(status: LspStatus): { color: string; label: string } {
  switch (status) {
    case 'ready':
      return { color: 'teal', label: 'LSP: 接続済み' };
    case 'connecting':
      return { color: 'blue', label: 'LSP: 接続中…' };
    case 'unavailable':
      return { color: 'gray', label: 'LSP: 利用不可' };
    case 'disconnected':
      return { color: 'orange', label: 'LSP: 切断' };
  }
}
