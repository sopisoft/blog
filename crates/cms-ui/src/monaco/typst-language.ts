import type * as Monaco from 'monaco-editor';

let registered = false;

export function registerTypstLanguage(monaco: typeof Monaco): void {
  if (registered) return;
  registered = true;

  if (!monaco.languages.getLanguages().some((lang) => lang.id === 'typst')) {
    monaco.languages.register({ id: 'typst', extensions: ['.typ'], aliases: ['Typst', 'typst'] });
  }

  monaco.languages.setLanguageConfiguration('typst', {
    comments: { lineComment: '//', blockComment: ['/*', '*/'] },
    brackets: [
      ['{', '}'],
      ['[', ']'],
      ['(', ')'],
    ],
    autoClosingPairs: [
      { open: '{', close: '}' },
      { open: '[', close: ']' },
      { open: '(', close: ')' },
      { open: '"', close: '"', notIn: ['string'] },
      { open: '$', close: '$' },
      { open: '`', close: '`' },
    ],
    surroundingPairs: [
      { open: '{', close: '}' },
      { open: '[', close: ']' },
      { open: '(', close: ')' },
      { open: '"', close: '"' },
      { open: '$', close: '$' },
      { open: '*', close: '*' },
      { open: '_', close: '_' },
      { open: '`', close: '`' },
    ],
  });

  monaco.languages.setMonarchTokensProvider('typst', {
    keywords: [
      'let',
      'set',
      'show',
      'if',
      'else',
      'for',
      'in',
      'while',
      'break',
      'continue',
      'return',
      'import',
      'include',
      'as',
      'and',
      'or',
      'not',
      'none',
      'auto',
      'true',
      'false',
      'context',
    ],
    tokenizer: {
      root: [
        [/\/\/.*$/, 'comment'],
        [/\/\*/, 'comment', '@comment'],
        [/^=+\s+.*$/, 'keyword.heading'],
        [/```[\w-]*/, 'string.raw', '@rawBlock'],
        [/`[^`]*`/, 'string.raw'],
        [/\$[^$\n]*\$/, 'variable.math'],
        [/\$/, 'variable.math', '@mathBlock'],
        [/"/, 'string', '@string'],
        [/#(?:let|set|show|if|else|for|while|import|include|return|context)\b/, 'keyword'],
        [/#[a-zA-Z_][\w-]*/, 'entity.name.function'],
        [/<[a-zA-Z_][\w-]*>/, 'type.identifier'],
        [/@[a-zA-Z_][\w-]*/, 'variable.reference'],
        [/\*[^*\n]+\*/, 'strong'],
        [/_[^_\n]+_/, 'emphasis'],
        [/\b\d+(?:\.\d+)?(?:pt|mm|cm|in|em|fr|%|deg|rad)\b/, 'number.unit'],
        [/\b\d+(?:\.\d+)?\b/, 'number'],
        [/[a-zA-Z_][\w-]*/, { cases: { '@keywords': 'keyword', '@default': 'identifier' } }],
        [/[{}()[\]]/, '@brackets'],
      ],
      comment: [
        [/[^/*]+/, 'comment'],
        [/\/\*/, 'comment', '@push'],
        [/\*\//, 'comment', '@pop'],
        [/[/*]/, 'comment'],
      ],
      string: [
        [/[^\\"]+/, 'string'],
        [/\\./, 'string.escape'],
        [/"/, 'string', '@pop'],
      ],
      rawBlock: [
        [/```/, 'string.raw', '@pop'],
        [/[^`]+/, 'string.raw'],
        [/`/, 'string.raw'],
      ],
      mathBlock: [
        [/\$/, 'variable.math', '@pop'],
        [/[^$]+/, 'variable.math'],
      ],
    },
  });
}
