export type Binary = {
  id: string;
  name: string;
  mime: string;
  path: string;
  suggestedPath: string;
};

export type HistoryEntry = { id: string; date: string; action: string };

export type HistorySnapshot = {
  title: string;
  urlSlug: string;
  source: string;
  entry?: HistoryEntry;
};

export type ArticleRef = { id: string; slug: string; title: string };

export type EditorData = {
  kind: 'editor';
  slug: string;
  title: string;
  urlSlug: string;
  description: string;
  tags: string[];
  allTags: string[];
  articles: ArticleRef[];
  source: string;
  revision: string;
  status: string;
  publishedRevision: string | null;
  pending: boolean;
  dirty: boolean;
  media: Binary[];
  history: HistoryEntry[];
  preview: string | null;
  error: string | null;
};

export type AuthData = {
  kind: 'auth';
  title: string;
  mode?: 'register' | 'login';
  label?: string;
  next?: string;
  needsSecret?: boolean;
  keys?: { id: string; label: string }[];
};

export type BinaryUsage = {
  title: string | null;
  draft: string | null;
  published: string | null;
  history: boolean;
};

export type BinaryItem = {
  binary: Binary;
  folder: string;
  size: number | null;
  articles: Record<string, BinaryUsage>;
};

export type Page =
  | EditorData
  | AuthData
  | {
      kind: 'index';
      articles: [string, { title: string; url_slug?: string | null }, string][];
      pending: boolean;
    }
  | {
      kind: 'binaries';
      items: BinaryItem[];
    }
  | {
      kind: 'history';
      slug: string;
      revision: string;
      title: string;
      urlSlug: string;
      source: string;
      entry: HistoryEntry;
      media: Binary[];
      current: HistorySnapshot;
      previous: HistorySnapshot | null;
    }
  | { kind: 'conflict'; slug: string; title: string; source: string; urlSlug: string | null }
  | { kind: 'error'; message: string };

export type LibraryData = {
  files: Binary[];
  items: {
    binary: Binary;
    articles: Record<string, { draft: string | null; published: string | null; history: boolean }>;
  }[];
};

export type BinaryUpdate = {
  revision: string;
  status: string;
  history: HistoryEntry[];
  files: Binary[];
};
