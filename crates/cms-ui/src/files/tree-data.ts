import type { TreeNodeData } from '@mantine/core';
import type { Binary } from '../types';

export const MAIN_NODE_VALUE = '__main__';
export const BUILTIN_NODE_VALUE = '__builtin__';
export const ROOT_NODE_VALUE = '__root__';
export const DIR_PREFIX = 'dir:';
export const FILE_PREFIX = 'file:';

type MutableFolder = {
  folders: Map<string, MutableFolder>;
  files: { name: string; id: string }[];
};

function ensureFolder(root: MutableFolder, parts: string[]): MutableFolder {
  let folder = root;
  for (const part of parts) {
    if (!part) continue;
    let next = folder.folders.get(part);
    if (!next) {
      next = { folders: new Map(), files: [] };
      folder.folders.set(part, next);
    }
    folder = next;
  }
  return folder;
}

function toTreeNodes(folder: MutableFolder, prefix: string): TreeNodeData[] {
  const dirs: TreeNodeData[] = [...folder.folders]
    .toSorted(([a], [b]) => a.localeCompare(b))
    .map(([name, child]) => {
      const nextPrefix = `${prefix}${name}/`;
      return {
        value: `${DIR_PREFIX}${nextPrefix}`,
        label: name,
        children: toTreeNodes(child, nextPrefix),
      };
    });

  const leaves: TreeNodeData[] = folder.files
    .toSorted((a, b) => a.name.localeCompare(b.name))
    .map(({ name, id }) => ({
      value: `${FILE_PREFIX}${id}`,
      label: name,
    }));

  return [...dirs, ...leaves];
}

export function buildFolderTreeNodes(
  entries: { id: string; path: string }[],
  emptyFolders: string[] = []
): TreeNodeData[] {
  const root: MutableFolder = { folders: new Map(), files: [] };
  for (const folder of emptyFolders) {
    const trimmed = folder.trim().replace(/^\/+|\/+$/g, '');
    if (trimmed) ensureFolder(root, trimmed.split('/'));
  }
  for (const entry of entries) {
    const parts = entry.path.split('/');
    const name = parts.pop() ?? entry.path;
    const folder = ensureFolder(root, parts);
    folder.files.push({ name, id: entry.id });
  }
  return toTreeNodes(root, '');
}

export function buildTreeData(files: Binary[]): TreeNodeData[] {
  return [
    { value: MAIN_NODE_VALUE, label: 'main.typ' },
    { value: BUILTIN_NODE_VALUE, label: 'builtin.typ' },
    ...buildFolderTreeNodes(files.map((file) => ({ id: file.id, path: file.path }))),
  ];
}

export function parentFolder(path: string): string {
  const idx = path.lastIndexOf('/');
  return idx === -1 ? '' : path.slice(0, idx + 1);
}

export function resolveDropMove(
  draggedNode: string,
  targetNode: string,
  position: 'before' | 'after' | 'inside',
  files: Binary[]
): { id: string; newPath: string } | null {
  if (!draggedNode.startsWith(FILE_PREFIX)) return null;
  const id = draggedNode.slice(FILE_PREFIX.length);
  const file = files.find((item) => item.id === id);
  if (!file) return null;

  const baseName = file.path.split('/').pop() ?? file.name;
  let targetFolder = '';

  if (targetNode === MAIN_NODE_VALUE) {
    targetFolder = '';
  } else if (targetNode.startsWith(DIR_PREFIX)) {
    const dirPath = targetNode.slice(DIR_PREFIX.length);
    targetFolder = position === 'inside' ? dirPath : parentFolder(dirPath.slice(0, -1));
  } else if (targetNode.startsWith(FILE_PREFIX)) {
    const targetId = targetNode.slice(FILE_PREFIX.length);
    const targetFile = files.find((item) => item.id === targetId);
    if (!targetFile) return null;
    targetFolder = parentFolder(targetFile.path);
  } else {
    return null;
  }

  const newPath = `${targetFolder}${baseName}`;
  if (newPath === file.path) return null;
  return { id, newPath };
}

export type BinaryDropAction =
  | { kind: 'move-file'; id: string; targetFolder: string }
  | { kind: 'move-folder'; from: string; to: string };

export function resolveBinaryDrop(
  draggedNode: string,
  targetNode: string,
  _position: 'before' | 'after' | 'inside',
  folderOf: (id: string) => string | undefined
): BinaryDropAction | null {
  let targetFolder: string | null = null;
  if (targetNode === ROOT_NODE_VALUE) {
    targetFolder = '';
  } else if (targetNode.startsWith(DIR_PREFIX)) {
    targetFolder = targetNode.slice(DIR_PREFIX.length).replace(/\/$/, '');
  } else if (targetNode.startsWith(FILE_PREFIX)) {
    const targetId = targetNode.slice(FILE_PREFIX.length);
    targetFolder = folderOf(targetId) ?? null;
  }
  if (targetFolder === null) return null;

  if (draggedNode.startsWith(FILE_PREFIX)) {
    const id = draggedNode.slice(FILE_PREFIX.length);
    const current = folderOf(id);
    if (current === undefined || current === targetFolder) return null;
    return { kind: 'move-file', id, targetFolder };
  }

  if (draggedNode.startsWith(DIR_PREFIX)) {
    const from = draggedNode.slice(DIR_PREFIX.length).replace(/\/$/, '');
    const leaf = from.split('/').pop() ?? from;
    const to = targetFolder === '' ? leaf : `${targetFolder}/${leaf}`;
    if (!from || to === from || to.startsWith(`${from}/`)) return null;
    return { kind: 'move-folder', from, to };
  }

  return null;
}

const EDITABLE_EXTENSIONS = ['.typ', '.bib', '.txt', '.md', '.json', '.toml', '.yaml', '.yml', '.csv', '.css'];

export function isEditableTextFile(file: Binary): boolean {
  if (file.mime.startsWith('image/')) return false;
  const lower = file.path.toLocaleLowerCase();
  return EDITABLE_EXTENSIONS.some((ext) => lower.endsWith(ext));
}

export function defaultFileContent(virtualPath: string): string {
  if (virtualPath.endsWith('.typ')) return `// ${virtualPath}\n`;
  if (virtualPath.endsWith('.bib')) return `% ${virtualPath}\n`;
  return '\n';
}
