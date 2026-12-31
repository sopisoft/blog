import {
  createTemporaryReferenceSet,
  decodeAction,
  decodeFormState,
  decodeReply,
  loadServerAction,
  renderToReadableStream,
} from '@vitejs/plugin-rsc/rsc';
import { unstable_matchRSCServerRequest as matchRSCServerRequest } from 'react-router';
import { routes } from './routes/config';
import { isAbortError, isPageRoute, upstream } from './server/upstream';

function fetchServer(request: Request): Promise<Response> {
  return matchRSCServerRequest({
    createTemporaryReferenceSet,
    decodeAction,
    decodeFormState,
    decodeReply,
    loadServerAction,
    request,
    routes: routes(),
    generateResponse(match, options) {
      return new Response(renderToReadableStream(match.payload, options), {
        status: match.statusCode,
        headers: match.headers,
      });
    },
  });
}

function withSecurityHeaders(response: Response): Response {
  const headers = new Headers(response.headers);
  headers.set('Cache-Control', 'no-store');
  headers.set('X-Content-Type-Options', 'nosniff');
  headers.set('X-Frame-Options', 'DENY');
  headers.set('Referrer-Policy', 'no-referrer');
  headers.set('Permissions-Policy', 'camera=(), microphone=(), geolocation=()');
  if (headers.get('content-type')?.includes('text/html')) {
    headers.set(
      'Content-Security-Policy',
      `default-src 'none'; script-src 'self' 'unsafe-inline'${import.meta.env.DEV ? " 'unsafe-eval'" : ''}; worker-src 'self' blob:; connect-src 'self' ws: wss:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; img-src 'self' data:; frame-src 'self' about: https:; form-action 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'`
    );
  }
  return new Response(response.body, { status: response.status, headers });
}

export default {
  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    const accept = request.headers.get('accept') ?? '';
    const isRscData =
      url.pathname === '/.manifest' || url.pathname.endsWith('.rsc') || accept.includes('text/x-component');
    const isHtmlDoc = request.method === 'GET' && accept.includes('text/html') && isPageRoute(url.pathname);

    if (!isRscData && !isHtmlDoc) {
      try {
        return await upstream(request, url);
      } catch (error) {
        if (isAbortError(error, request.signal)) {
          return new Response(null, { status: 499 });
        }
        console.error('CMS proxy failed', error);
        return Response.json(
          { kind: 'error', message: 'CMS API に接続できません。' },
          { status: 503, headers: { 'Cache-Control': 'no-store' } }
        );
      }
    }

    try {
      const ssr = await import.meta.viteRsc.loadModule<typeof import('./entry.ssr')>('ssr', 'index');
      const response = await ssr.generateHTML(request, await fetchServer(request));
      return withSecurityHeaders(response);
    } catch (error) {
      if (isAbortError(error, request.signal)) {
        return new Response(null, { status: 499 });
      }
      throw error;
    }
  },
};

if (import.meta.hot) {
  import.meta.hot.accept();
}
