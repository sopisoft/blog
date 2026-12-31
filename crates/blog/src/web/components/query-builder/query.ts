export type TagGroup = 'all' | 'any' | 'not';

export type BuilderState = {
  all: string;
  phrase: string;
  any: string;
  not: string;
  tags: Record<TagGroup, string[]>;
  since: string;
  until: string;
};

export type HydratedQuery = {
  since?: string;
  until?: string;
  tags: Record<TagGroup, string[]>;
};

export function quoteIfNeeded(term: string): string {
  return /\s/.test(term) ? `"${term.replaceAll('"', '')}"` : term;
}

export function splitTerms(raw: string): string[] {
  const trimmed = raw.trim();
  if (!trimmed) return [];
  const separator = /[,、]/.test(trimmed) ? /[,、]+/ : /[\s\u3000]+/;
  return trimmed
    .split(separator)
    .map((part) => part.trim())
    .filter(Boolean);
}

export function normalizeTag(raw: string): string {
  return raw
    .trim()
    .replace(/^[-#]+/, '')
    .trim()
    .slice(0, 32);
}

export function buildQueryString(state: BuilderState): string {
  const parts: string[] = [];

  for (const word of splitTerms(state.all)) {
    parts.push(quoteIfNeeded(word));
  }

  const phrase = state.phrase.replaceAll('"', '').trim();
  if (phrase) parts.push(`"${phrase}"`);

  const anyWords = splitTerms(state.any);
  if (anyWords.length === 1) {
    parts.push(quoteIfNeeded(anyWords[0]));
  } else if (anyWords.length > 1) {
    parts.push(`(${anyWords.map(quoteIfNeeded).join(' OR ')})`);
  }

  for (const word of splitTerms(state.not)) {
    const clean = word.replace(/^-+/, '');
    if (clean) parts.push(`-${quoteIfNeeded(clean)}`);
  }

  for (const tag of state.tags.all) {
    parts.push(`#${tag}`);
  }

  const anyTags = state.tags.any.map((t) => `#${t}`);
  if (anyTags.length === 1) {
    parts.push(anyTags[0]);
  } else if (anyTags.length > 1) {
    parts.push(`(${anyTags.join(' OR ')})`);
  }

  for (const tag of state.tags.not) {
    parts.push(`-#${tag}`);
  }

  if (/^\d{4}-\d{2}-\d{2}$/.test(state.since)) parts.push(`since:${state.since}`);
  if (/^\d{4}-\d{2}-\d{2}$/.test(state.until)) parts.push(`until:${state.until}`);

  return parts.join(' ');
}

export function hydrateQueryString(raw: string): HydratedQuery {
  const result: HydratedQuery = { tags: { all: [], any: [], not: [] } };
  const sinceMatch = raw.match(/(?:^|\s)since:(\d{4}-\d{2}-\d{2})(?=\s|$)/i);
  const untilMatch = raw.match(/(?:^|\s)until:(\d{4}-\d{2}-\d{2})(?=\s|$)/i);
  if (sinceMatch) result.since = sinceMatch[1];
  if (untilMatch) result.until = untilMatch[1];

  const orGroup = raw.match(/\((#[^\s()"']+(?:\s+OR\s+#[^\s()"']+)+)\)/);
  const orTags = new Set<string>();
  if (orGroup) {
    for (const match of orGroup[1].matchAll(/#([^\s()"']+)/g)) {
      result.tags.any.push(match[1]);
      orTags.add(match[1].toLowerCase());
    }
  }

  for (const match of raw.matchAll(/(?:^|[\s(])(-?)#([^\s()"']+)/g)) {
    if (match[1] === '-') {
      result.tags.not.push(match[2]);
    } else if (!orTags.has(match[2].toLowerCase())) {
      result.tags.all.push(match[2]);
    }
  }
  return result;
}
