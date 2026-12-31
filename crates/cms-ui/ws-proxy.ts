import { request as httpRequest, type IncomingMessage } from 'node:http';
import { request as httpsRequest } from 'node:https';
import type { Duplex } from 'node:stream';

const lspPath = /^\/articles\/[-a-z0-9]+\/lsp$/;
const forwardedHeaders = [
  'cookie',
  'host',
  'origin',
  'forwarded',
  'x-forwarded-for',
  'x-forwarded-host',
  'x-forwarded-proto',
  'upgrade',
  'connection',
  'sec-websocket-key',
  'sec-websocket-version',
  'sec-websocket-protocol',
  'sec-websocket-extensions',
] as const;

const api = new URL(process.env.CMS_API_URL ?? `http://127.0.0.1:${process.env.CMS_BACKEND_PORT ?? 3002}`);

type UpgradeServer = {
  on(event: 'upgrade', listener: (req: IncomingMessage, socket: Duplex, head: Buffer) => void): unknown;
};

export function attachLspProxy(server: UpgradeServer | null | undefined): void {
  if (!server) return;
  server.on('upgrade', (req: IncomingMessage, socket: Duplex, head: Buffer) => {
    const url = new URL(req.url ?? '/', `http://${req.headers.host ?? 'localhost'}`);
    if (!lspPath.test(url.pathname)) return;

    const target = new URL(api);
    target.pathname = url.pathname;
    target.search = url.search;

    const headers: Record<string, string | string[]> = {};
    for (const name of forwardedHeaders) {
      const value = req.headers[name];
      if (value !== undefined) headers[name] = value;
    }

    const send = target.protocol === 'https:' ? httpsRequest : httpRequest;
    const upstream = send(target, { method: 'GET', headers });

    upstream.on('upgrade', (res, upstreamSocket, upstreamHead) => {
      const lines = [`HTTP/1.1 ${res.statusCode ?? 101} ${res.statusMessage ?? 'Switching Protocols'}`];
      for (let i = 0; i < res.rawHeaders.length; i += 2) {
        const headerName = res.rawHeaders[i];
        const headerValue = res.rawHeaders[i + 1];
        if (headerName !== undefined && headerValue !== undefined) {
          lines.push(`${headerName}: ${headerValue}`);
        }
      }
      socket.write(`${lines.join('\r\n')}\r\n\r\n`);
      if (upstreamHead.length > 0) socket.write(upstreamHead);
      if (head.length > 0) upstreamSocket.write(head);

      upstreamSocket.pipe(socket);
      socket.pipe(upstreamSocket);

      const close = (): void => {
        socket.destroy();
        upstreamSocket.destroy();
      };
      socket.on('error', close);
      upstreamSocket.on('error', close);
    });

    upstream.on('response', (res) => {
      const lines = [`HTTP/1.1 ${res.statusCode ?? 502} ${res.statusMessage ?? 'Bad Gateway'}`];
      for (let i = 0; i < res.rawHeaders.length; i += 2) {
        const headerName = res.rawHeaders[i];
        const headerValue = res.rawHeaders[i + 1];
        if (headerName !== undefined && headerValue !== undefined) {
          lines.push(`${headerName}: ${headerValue}`);
        }
      }
      socket.write(`${lines.join('\r\n')}\r\n\r\n`);
      res.pipe(socket);
    });

    upstream.on('error', () => {
      socket.write('HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n');
      socket.destroy();
    });

    upstream.end();
  });
}
