import type * as Monaco from 'monaco-editor';
import { mapSeverity } from './converters';
import { registerTypstLspProviders } from './providers';
import { DOC_URI, type JsonRpcMessage, type LspDiagnostic, type LspStatus, ROOT_URI } from './types';

export type { LspStatus } from './types';

export class TypstLspClient {
  private ws: WebSocket | null = null;
  private nextId = 1;
  private versions = new Map<string, number>();
  private pending = new Map<number, { resolve: (value: unknown) => void; reject: (error: Error) => void }>();
  private disposables: Monaco.IDisposable[] = [];
  private disposed = false;
  private initialized = false;
  private everConnected = false;

  constructor(
    private readonly monaco: typeof Monaco,
    private readonly getActiveModel: () => Monaco.editor.ITextModel | null,
    private readonly wsUrl: string,
    private readonly onStatus: (status: LspStatus) => void
  ) {
    this.connect();
  }

  private connect(): void {
    if (this.disposed) return;
    this.onStatus('connecting');
    const ws = new WebSocket(this.wsUrl);
    this.ws = ws;

    ws.addEventListener('open', () => {
      if (this.disposed) {
        ws.close();
        return;
      }
      this.everConnected = true;
      void this.initialize();
    });

    ws.addEventListener('message', (event) => {
      if (typeof event.data !== 'string') return;
      try {
        this.handleMessage(JSON.parse(event.data) as JsonRpcMessage);
      } catch {
        // Ignore malformed messages.
      }
    });

    ws.addEventListener('close', () => {
      this.rejectPending('LSP connection closed');
      this.initialized = false;
      this.versions.clear();
      if (!this.disposed) {
        this.onStatus(this.everConnected ? 'disconnected' : 'unavailable');
      }
    });

    ws.addEventListener('error', () => {
      if (!this.disposed && !this.everConnected) {
        this.onStatus('unavailable');
      }
    });
  }

  private send(message: JsonRpcMessage): void {
    if (this.ws?.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(message));
    }
  }

  private request<T>(method: string, params: unknown): Promise<T> {
    if (this.disposed || this.ws?.readyState !== WebSocket.OPEN) {
      return Promise.reject(new Error('LSP not connected'));
    }
    const id = this.nextId++;
    return new Promise<T>((resolve, reject) => {
      this.pending.set(id, { resolve: (value) => resolve(value as T), reject });
      this.send({ jsonrpc: '2.0', id, method, params });
    });
  }

  private notify(method: string, params: unknown): void {
    this.send({ jsonrpc: '2.0', method, params });
  }

  private rejectPending(reason: string): void {
    const error = new Error(reason);
    for (const entry of this.pending.values()) entry.reject(error);
    this.pending.clear();
  }

  private handleMessage(message: JsonRpcMessage): void {
    if (message.id !== undefined && message.method === undefined) {
      const entry = this.pending.get(message.id);
      if (entry) {
        this.pending.delete(message.id);
        if (message.error) entry.reject(new Error(message.error.message));
        else entry.resolve(message.result);
      }
      return;
    }

    if (message.id !== undefined && message.method !== undefined) {
      if (message.method === 'workspace/configuration') {
        const items = (message.params as { items?: unknown[] } | undefined)?.items ?? [];
        this.send({
          jsonrpc: '2.0',
          id: message.id,
          result: items.map(() => ({ exportPdf: 'never', formatterMode: 'typstyle' })),
        });
      } else {
        this.send({ jsonrpc: '2.0', id: message.id, result: null });
      }
      return;
    }

    if (message.method === 'textDocument/publishDiagnostics') {
      const params = message.params as { uri?: string; diagnostics?: LspDiagnostic[] } | undefined;
      if (!params?.uri) return;
      const targetModel = this.monaco.editor.getModel(this.monaco.Uri.parse(params.uri));
      if (!targetModel) return;
      const markers: Monaco.editor.IMarkerData[] = (params.diagnostics ?? []).map((diag) => ({
        severity: mapSeverity(this.monaco, diag.severity),
        message: diag.message,
        source: diag.source ?? 'tinymist',
        startLineNumber: diag.range.start.line + 1,
        startColumn: diag.range.start.character + 1,
        endLineNumber: diag.range.end.line + 1,
        endColumn: Math.max(diag.range.end.character + 1, diag.range.start.character + 2),
      }));
      this.monaco.editor.setModelMarkers(targetModel, 'tinymist', markers);
    }
  }

  private async initialize(): Promise<void> {
    try {
      await this.request('initialize', {
        processId: null,
        clientInfo: { name: 'Blog CMS', version: '1.0.0' },
        rootUri: ROOT_URI,
        workspaceFolders: [{ uri: ROOT_URI, name: 'workspace' }],
        initializationOptions: { exportPdf: 'never', formatterMode: 'typstyle' },
        capabilities: {
          workspace: { configuration: true },
          textDocument: {
            synchronization: { didSave: false, willSave: false, willSaveWaitUntil: false },
            completion: {
              completionItem: { snippetSupport: true, documentationFormat: ['markdown', 'plaintext'] },
            },
            hover: { contentFormat: ['markdown', 'plaintext'] },
            signatureHelp: {
              signatureInformation: {
                documentationFormat: ['markdown', 'plaintext'],
                parameterInformation: { labelOffsetSupport: true },
              },
            },
            formatting: { dynamicRegistration: false },
            publishDiagnostics: { relatedInformation: true },
          },
        },
      });
      if (this.disposed) return;
      this.notify('initialized', {});
      this.initialized = true;
      const mainModel = this.monaco.editor.getModel(this.monaco.Uri.parse(DOC_URI));
      if (mainModel) {
        this.syncDocument(DOC_URI, mainModel.getValue());
      }
      const active = this.getActiveModel();
      if (active && active.uri.toString() !== DOC_URI && active.uri.toString().endsWith('.typ')) {
        this.syncDocument(active.uri.toString(), active.getValue());
      }
      this.disposables = registerTypstLspProviders(this.monaco, {
        isReady: () => this.initialized,
        request: (method, params) => this.request(method, params),
      });
      this.onStatus('ready');
    } catch {
      if (!this.disposed) this.onStatus('unavailable');
    }
  }

  syncDocument(uri: string, text: string): void {
    if (!this.initialized || this.disposed || !uri.endsWith('.typ')) return;
    const current = this.versions.get(uri);
    if (current === undefined) {
      this.versions.set(uri, 1);
      this.notify('textDocument/didOpen', {
        textDocument: { uri, languageId: 'typst', version: 1, text },
      });
    } else {
      const next = current + 1;
      this.versions.set(uri, next);
      this.notify('textDocument/didChange', {
        textDocument: { uri, version: next },
        contentChanges: [{ text }],
      });
    }
  }

  dispose(): void {
    this.disposed = true;
    for (const disposable of this.disposables) disposable.dispose();
    this.disposables = [];
    for (const model of this.monaco.editor.getModels()) {
      this.monaco.editor.setModelMarkers(model, 'tinymist', []);
    }
    this.rejectPending('LSP client disposed');
    if (this.ws) {
      if (this.ws.readyState === WebSocket.OPEN && this.initialized) {
        this.notify('exit', null);
      }
      this.ws.close();
      this.ws = null;
    }
  }
}
