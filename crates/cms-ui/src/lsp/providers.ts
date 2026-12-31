import type * as Monaco from 'monaco-editor';
import { mapCompletionKind, toLspPosition, toMarkdown, toMonacoRange } from './converters';
import { type LspCompletionItem, type LspHover, type LspSignatureHelp, type LspTextEdit, ROOT_URI } from './types';

export type LspRequester = {
  isReady: () => boolean;
  request: <T>(method: string, params: unknown) => Promise<T>;
};

function isWorkspaceModel(model: Monaco.editor.ITextModel): boolean {
  return model.uri.toString().startsWith(`${ROOT_URI}/`);
}

export function registerTypstLspProviders(monaco: typeof Monaco, requester: LspRequester): Monaco.IDisposable[] {
  return [
    monaco.languages.registerCompletionItemProvider('typst', {
      triggerCharacters: ['#', '.', '(', ',', '"', '/', ':', '@', '$'],
      provideCompletionItems: async (currentModel, position) => {
        if (!isWorkspaceModel(currentModel) || !requester.isReady()) return { suggestions: [] };
        try {
          const result = await requester.request<LspCompletionItem[] | { items: LspCompletionItem[] } | null>(
            'textDocument/completion',
            { textDocument: { uri: currentModel.uri.toString() }, position: toLspPosition(position) }
          );
          if (!result) return { suggestions: [] };
          const items = Array.isArray(result) ? result : (result.items ?? []);
          const word = currentModel.getWordUntilPosition(position);
          const defaultRange = new monaco.Range(
            position.lineNumber,
            word.startColumn,
            position.lineNumber,
            word.endColumn
          );
          const suggestions: Monaco.languages.CompletionItem[] = items.map((item) => ({
            label: item.label,
            kind: mapCompletionKind(monaco, item.kind),
            detail: item.detail,
            documentation: toMarkdown(item.documentation),
            sortText: item.sortText,
            filterText: item.filterText,
            insertText: item.textEdit?.newText ?? item.insertText ?? item.label,
            insertTextRules:
              item.insertTextFormat === 2 ? monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet : undefined,
            range: item.textEdit ? toMonacoRange(monaco, item.textEdit.range) : defaultRange,
          }));
          return { suggestions };
        } catch {
          return { suggestions: [] };
        }
      },
    }),

    monaco.languages.registerHoverProvider('typst', {
      provideHover: async (currentModel, position) => {
        if (!isWorkspaceModel(currentModel) || !requester.isReady()) return null;
        try {
          const hover = await requester.request<LspHover | null>('textDocument/hover', {
            textDocument: { uri: currentModel.uri.toString() },
            position: toLspPosition(position),
          });
          if (!hover) return null;
          const raw = Array.isArray(hover.contents) ? hover.contents : [hover.contents];
          const contents = raw
            .map((entry) => toMarkdown(entry))
            .filter((entry): entry is Monaco.IMarkdownString => Boolean(entry));
          if (contents.length === 0) return null;
          return { contents, range: hover.range ? toMonacoRange(monaco, hover.range) : undefined };
        } catch {
          return null;
        }
      },
    }),

    monaco.languages.registerSignatureHelpProvider('typst', {
      signatureHelpTriggerCharacters: ['(', ','],
      provideSignatureHelp: async (currentModel, position) => {
        if (!isWorkspaceModel(currentModel) || !requester.isReady()) return null;
        try {
          const help = await requester.request<LspSignatureHelp | null>('textDocument/signatureHelp', {
            textDocument: { uri: currentModel.uri.toString() },
            position: toLspPosition(position),
          });
          if (!help || help.signatures.length === 0) return null;
          return {
            value: {
              signatures: help.signatures.map((sig) => ({
                label: sig.label,
                documentation: toMarkdown(sig.documentation),
                parameters: (sig.parameters ?? []).map((param) => ({
                  label: param.label,
                  documentation: toMarkdown(param.documentation),
                })),
              })),
              activeSignature: help.activeSignature ?? 0,
              activeParameter: help.activeParameter ?? 0,
            },
            dispose(): void {},
          };
        } catch {
          return null;
        }
      },
    }),
    monaco.languages.registerDocumentFormattingEditProvider('typst', {
      provideDocumentFormattingEdits: async (currentModel, options) => {
        if (!isWorkspaceModel(currentModel) || !requester.isReady()) return [];
        try {
          const edits = await requester.request<LspTextEdit[] | null>('textDocument/formatting', {
            textDocument: { uri: currentModel.uri.toString() },
            options: { tabSize: options.tabSize, insertSpaces: options.insertSpaces },
          });
          if (!Array.isArray(edits)) return [];
          return edits.map((edit) => ({
            range: toMonacoRange(monaco, edit.range),
            text: edit.newText,
          }));
        } catch {
          return [];
        }
      },
    }),
  ];
}
