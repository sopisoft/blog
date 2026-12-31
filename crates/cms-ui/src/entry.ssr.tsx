import { createFromReadableStream, getClientEntryUrl } from '@vitejs/plugin-rsc/ssr';
import type { ReactFormState } from 'react-dom/client';
import { renderToReadableStream as renderHTMLToReadableStream } from 'react-dom/server.edge';
import {
  unstable_routeRSCServerRequest as routeRSCServerRequest,
  unstable_RSCStaticRouter as RSCStaticRouter,
} from 'react-router';
import { isAbortError } from './server/upstream';

function isRenderAbort(error: unknown, signal: AbortSignal): boolean {
  if (isAbortError(error, signal)) return true;
  return error instanceof Error && error.message.includes('The render was aborted');
}

export async function generateHTML(request: Request, serverResponse: Response): Promise<Response> {
  return await routeRSCServerRequest({
    request,
    serverResponse,
    createFromReadableStream,
    async renderHTML(getPayload) {
      const payload = await getPayload();
      const formState = (payload.type === 'render' ? payload.formState : undefined) as ReactFormState | undefined;
      const bootstrapScriptContent = `import(${JSON.stringify(getClientEntryUrl())})`;

      return await renderHTMLToReadableStream(<RSCStaticRouter getPayload={getPayload} />, {
        bootstrapScriptContent,
        formState,
        signal: request.signal,
        onError(error) {
          if (isRenderAbort(error, request.signal)) return;
          console.error(error);
        },
      });
    },
  });
}
