import { readFile } from 'node:fs/promises';
import { createServer, type IncomingMessage, type ServerResponse } from 'node:http';
import { Readable } from 'node:stream';
import { attachLspProxy } from './ws-proxy.ts';

process.env.NODE_ENV = 'production';

// Guard against react-router RSC TransformStream enqueue after client abort.
process.on('uncaughtException', (error: NodeJS.ErrnoException) => {
  if (error.code === 'ERR_INVALID_STATE' && error.message.includes('Unable to enqueue')) {
    return;
  }
  console.error(error);
  process.exit(1);
});

const entryPath = './dist/rsc/index.js';
const { default: app } = (await import(entryPath)) as {
  default: { fetch: (request: Request) => Promise<Response> };
};

const contentTypes: Record<string, string> = {
  js: 'text/javascript',
  css: 'text/css',
  ttf: 'font/ttf',
  woff: 'font/woff',
  woff2: 'font/woff2',
  svg: 'image/svg+xml',
};

const configuredOrigin = process.env.CMS_ORIGIN?.trim().replace(/\/+$/, '') || '';

function requestOrigin(req: IncomingMessage, host: string): string {
  if (configuredOrigin) return configuredOrigin;
  const forwarded = req.headers['x-forwarded-proto'];
  const proto = (Array.isArray(forwarded) ? forwarded[0] : forwarded)?.split(',')[0]?.trim();
  return `${proto === 'https' ? 'https' : 'http'}://${host}`;
}

function toWebRequest(req: IncomingMessage, host: string): Request {
  const url = new URL(req.url ?? '/', requestOrigin(req, host));
  const headers = new Headers();
  for (let i = 0; i < req.rawHeaders.length; i += 2) {
    const name = req.rawHeaders[i];
    const value = req.rawHeaders[i + 1];
    if (name !== undefined && value !== undefined) headers.append(name, value);
  }
  const hasBody = !['GET', 'HEAD'].includes(req.method ?? 'GET');
  return new Request(url, {
    method: req.method,
    headers,
    body: hasBody ? (Readable.toWeb(req) as ReadableStream<Uint8Array>) : undefined,
    // Node fetch Request requires duplex: 'half' when passing a stream body.
    ...(hasBody ? { duplex: 'half' } : {}),
  } as RequestInit);
}

async function sendWebResponse(res: ServerResponse, response: Response): Promise<void> {
  res.statusCode = response.status;
  for (const [name, value] of response.headers) {
    if (name.toLowerCase() !== 'set-cookie') {
      res.setHeader(name, value);
    }
  }
  const cookies = response.headers.getSetCookie();
  if (cookies.length > 0) {
    res.setHeader('set-cookie', cookies);
  }
  if (!response.body) {
    res.end();
    return;
  }
  const reader = response.body.getReader();
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      res.write(value);
    }
  } finally {
    res.end();
  }
}

const hostname = process.env.CMS_UI_IP ?? '127.0.0.1';
const port = Number(process.env.CMS_PORT ?? 3001);

const server = createServer((req, res) => {
  void (async () => {
    const url = new URL(req.url ?? '/', `http://${req.headers.host ?? `${hostname}:${port}`}`);
    if (url.pathname === '/favicon.svg' && ['GET', 'HEAD'].includes(req.method ?? 'GET')) {
      try {
        const content = await readFile(new URL('./dist/client/favicon.svg', import.meta.url));
        res.writeHead(200, {
          'Content-Type': 'image/svg+xml; charset=utf-8',
          'Cache-Control': 'public, max-age=86400',
          'X-Content-Type-Options': 'nosniff',
        });
        res.end(req.method === 'HEAD' ? undefined : content);
        return;
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error;
        res.writeHead(404);
        res.end();
        return;
      }
    }
    const asset = /^\/assets\/[\w.-]+\.(js|css|ttf|woff|woff2|svg)$/.exec(url.pathname);
    const ext = asset?.[1];
    const contentType = ext ? contentTypes[ext] : undefined;
    if (asset && contentType && ['GET', 'HEAD'].includes(req.method ?? 'GET')) {
      try {
        const content = await readFile(new URL(`./dist/client${url.pathname}`, import.meta.url));
        res.writeHead(200, {
          'Content-Type': contentType,
          'Cache-Control': 'public, max-age=31536000, immutable',
          'X-Content-Type-Options': 'nosniff',
        });
        res.end(req.method === 'HEAD' ? undefined : content);
        return;
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error;
        res.writeHead(404);
        res.end();
        return;
      }
    }
    const request = toWebRequest(req, req.headers.host ?? `${hostname}:${port}`);
    const response = await app.fetch(request);
    await sendWebResponse(res, response);
  })().catch((error: unknown) => {
    console.error('CMS UI error:', error);
    if (!res.headersSent) res.writeHead(500);
    res.end();
  });
});

attachLspProxy(server);
server.listen(port, hostname);
