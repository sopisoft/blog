import { request as httpRequest } from 'node:http';
import { request as httpsRequest } from 'node:https';
import { Readable } from 'node:stream';
import type { ReadableStream as NodeReadableStream } from 'node:stream/web';
import type { Page } from '../types';

const api = new URL(process.env.CMS_API_URL ?? `http://127.0.0.1:${process.env.CMS_BACKEND_PORT ?? 3002}`);
const pageRoute = /^\/(?:auth(?:\/keys)?|binaries|articles(?:\/[-a-z0-9]+(?:\/history\/[a-f0-9]+)?)?)?$/;
const forwardedHeaders = [
  'accept',
  'authorization',
  'cf-access-jwt-assertion',
  'content-type',
  'cookie',
  'host',
  'mcp-session-id',
  'origin',
  'forwarded',
  'x-forwarded-for',
  'x-forwarded-host',
  'x-forwarded-proto',
  'x-cms-enrollment',
];

export function isAbortError(error: unknown, signal?: AbortSignal): boolean {
  if (signal?.aborted) return true;
  if (!(error instanceof Error)) return false;
  return error.name === 'AbortError' || (error as NodeJS.ErrnoException).code === 'ABORT_ERR';
}

export function isPageRoute(pathname: string): boolean {
  const clean = pathname.replace(/\.rsc$/, '') || '/';
  return pageRoute.test(clean);
}

export async function upstream(request: Request, url: URL): Promise<Response> {
  if (request.signal.aborted) {
    return new Response(null, { status: 499 });
  }
  const target = new URL(api);
  target.pathname = url.pathname.replace(/\.rsc$/, '') || '/';
  target.search = url.search;
  const headers = new Headers();
  for (const name of forwardedHeaders) {
    const value = request.headers.get(name);
    if (value !== null) headers.set(name, value);
  }
  if (!headers.has('host')) headers.set('host', url.host);
  // Axum validates the browser-facing Host for local passkey enrollment.
  const send = target.protocol === 'https:' ? httpsRequest : httpRequest;
  return new Promise<Response>((resolve, reject) => {
    const connection = send(
      target,
      {
        method: request.method,
        headers: Object.fromEntries(headers),
        signal: request.signal,
      },
      (response) => {
        const result = new Headers();
        for (let index = 0; index < response.rawHeaders.length; index += 2) {
          const name = response.rawHeaders[index];
          const value = response.rawHeaders[index + 1];
          if (
            name !== undefined &&
            value !== undefined &&
            !['connection', 'keep-alive', 'transfer-encoding'].includes(name.toLowerCase())
          ) {
            result.append(name, value);
          }
        }
        result.set('cache-control', 'no-store');
        const status = response.statusCode ?? 502;
        const noBody = request.method === 'HEAD' || status === 204 || status === 205 || status === 304;
        if (noBody) response.resume();
        const body = noBody ? null : (Readable.toWeb(response) as ReadableStream<Uint8Array>);
        resolve(new Response(body, { status, headers: result }));
      }
    );
    connection.once('error', (error) => {
      if (isAbortError(error, request.signal)) {
        resolve(new Response(null, { status: 499 }));
      } else {
        reject(error);
      }
    });
    if (request.body) {
      const body = Readable.fromWeb(request.body as NodeReadableStream<Uint8Array>);
      body.once('error', (error) => {
        if (isAbortError(error, request.signal)) {
          connection.destroy();
          resolve(new Response(null, { status: 499 }));
        } else {
          connection.destroy(error);
        }
      });
      connection.once('close', () => body.destroy());
      body.pipe(connection);
    } else {
      connection.end();
    }
  });
}

export type LoadedCmsPage =
  | { kind: 'redirect'; location: string; status: number }
  | { kind: 'page'; data: Page; status: number };

export async function loadCmsPage(request: Request): Promise<LoadedCmsPage> {
  const url = new URL(request.url);
  const headers = new Headers();
  for (const name of forwardedHeaders) {
    if (name === 'content-type') continue;
    const value = request.headers.get(name);
    if (value !== null) headers.set(name, value);
  }
  headers.set('accept', 'application/json');
  const getRequest = new Request(url, { method: 'GET', headers, signal: request.signal });
  try {
    const response = await upstream(getRequest, url);
    if (response.status === 499) {
      return { kind: 'page', data: { kind: 'error', message: 'リクエストが中断されました。' }, status: 499 };
    }
    const location = response.headers.get('location');
    if (location) {
      await response.body?.cancel();
      return { kind: 'redirect', location, status: response.status };
    }
    if (response.headers.get('content-type')?.includes('application/json')) {
      const data = (await response.json()) as Page;
      if (data.kind) {
        return { kind: 'page', data, status: response.status };
      }
    }
    const message = response.status === 401 ? 'ログインし直してください。' : '操作を完了できませんでした。';
    return { kind: 'page', data: { kind: 'error', message }, status: response.status };
  } catch (error) {
    if (isAbortError(error, request.signal)) {
      return { kind: 'page', data: { kind: 'error', message: 'リクエストが中断されました。' }, status: 499 };
    }
    console.error('CMS request failed', error);
    return { kind: 'page', data: { kind: 'error', message: 'CMS API に接続できません。' }, status: 503 };
  }
}
