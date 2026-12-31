export type LspStatus = 'connecting' | 'ready' | 'unavailable' | 'disconnected';

export const DOC_URI = 'file:///workspace/main.typ';
export const ROOT_URI = 'file:///workspace';

export type JsonRpcMessage = {
  jsonrpc: '2.0';
  id?: number;
  method?: string;
  params?: unknown;
  result?: unknown;
  error?: { code: number; message: string };
};

export type LspPosition = { line: number; character: number };
export type LspRange = { start: LspPosition; end: LspPosition };
export type LspTextEdit = { range: LspRange; newText: string };

export type LspDiagnostic = {
  range: LspRange;
  severity?: number;
  message: string;
  source?: string;
};

export type LspMarkup = string | { kind?: string; value: string } | { language: string; value: string };

export type LspCompletionItem = {
  label: string;
  kind?: number;
  detail?: string;
  documentation?: LspMarkup;
  sortText?: string;
  filterText?: string;
  insertText?: string;
  insertTextFormat?: number;
  textEdit?: { range: LspRange; newText: string };
};

export type LspHover = {
  contents: LspMarkup | LspMarkup[];
  range?: LspRange;
};

export type LspSignatureHelp = {
  signatures: {
    label: string;
    documentation?: LspMarkup;
    parameters?: { label: string | [number, number]; documentation?: LspMarkup }[];
  }[];
  activeSignature?: number;
  activeParameter?: number;
};
