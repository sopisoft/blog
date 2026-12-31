import '@vitejs/plugin-react/preamble';
import {
  createFromReadableStream,
  createTemporaryReferenceSet,
  encodeReply,
  setServerCallback,
} from '@vitejs/plugin-rsc/browser';
import { startTransition, StrictMode } from 'react';
import { hydrateRoot, type ReactFormState } from 'react-dom/client';
import type { DataRouter } from 'react-router';
import {
  unstable_createCallServer as createCallServer,
  unstable_getRSCStream as getRSCStream,
  unstable_RSCHydratedRouter as RSCHydratedRouter,
  type unstable_RSCPayload as RSCServerPayload,
} from 'react-router/dom';

setServerCallback(
  createCallServer({
    createFromReadableStream,
    createTemporaryReferenceSet,
    encodeReply,
  })
);

void createFromReadableStream<RSCServerPayload>(getRSCStream()).then((payload) => {
  startTransition(() => {
    const formState = (payload.type === 'render' ? payload.formState : undefined) as ReactFormState | undefined;
    hydrateRoot(
      document,
      <StrictMode>
        <RSCHydratedRouter createFromReadableStream={createFromReadableStream} payload={payload} />
      </StrictMode>,
      { formState }
    );
  });
});

if (import.meta.hot) {
  import.meta.hot.on('rsc:update', () => {
    void (window as unknown as { __reactRouterDataRouter: DataRouter }).__reactRouterDataRouter.revalidate();
  });
}
