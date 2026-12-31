import type * as Monaco from 'monaco-editor';
import { registerTypstLanguage } from './typst-language';

let monacoReady: Promise<typeof Monaco> | null = null;

export async function loadMonaco(): Promise<typeof Monaco> {
  if (import.meta.env.SSR) {
    throw new Error('Monaco Editor is only available in the browser.');
  }
  if (!monacoReady) {
    monacoReady = (async () => {
      const monaco = await import('monaco-editor');
      const globalSelf = globalThis as typeof globalThis & {
        MonacoEnvironment?: { getWorker: () => Worker };
      };
      if (!globalSelf.MonacoEnvironment) {
        globalSelf.MonacoEnvironment = {
          getWorker() {
            return new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
          },
        };
      }
      registerTypstLanguage(monaco);
      return monaco;
    })();
  }
  return monacoReady;
}
