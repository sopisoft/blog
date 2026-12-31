import type * as Monaco from 'monaco-editor';
import type { ArticleRef } from '../types';

const INSIDE_QUOTES = /#post\(\s*"([^"]*)$/;
const BEFORE_QUOTES = /#post\(\s*$/;

export function registerPostCompletionProvider(
  monaco: typeof Monaco,
  getArticles: () => ArticleRef[]
): Monaco.IDisposable {
  return monaco.languages.registerCompletionItemProvider('typst', {
    triggerCharacters: ['"', '('],
    provideCompletionItems(model, position) {
      const linePrefix = model.getValueInRange({
        startLineNumber: position.lineNumber,
        startColumn: 1,
        endLineNumber: position.lineNumber,
        endColumn: position.column,
      });

      const quoted = INSIDE_QUOTES.exec(linePrefix);
      const unquoted = !quoted && BEFORE_QUOTES.test(linePrefix);
      if (!quoted && !unquoted) {
        return { suggestions: [] };
      }

      const typed = quoted?.[1] ?? '';
      const range: Monaco.IRange = {
        startLineNumber: position.lineNumber,
        startColumn: position.column - typed.length,
        endLineNumber: position.lineNumber,
        endColumn: position.column,
      };

      const suggestions: Monaco.languages.CompletionItem[] = getArticles().map((article) => ({
        label: { label: article.title, description: article.slug },
        kind: monaco.languages.CompletionItemKind.Reference,
        detail: article.id,
        documentation: `/posts/${article.slug}\nID: ${article.id}`,
        filterText: `${article.title} ${article.slug} ${article.id}`,
        insertText: unquoted ? `"${article.id}"` : article.id,
        range,
      }));

      return { suggestions };
    },
  });
}
