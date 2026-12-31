import type { TreeNodeData } from '@mantine/core';
import type { Binary } from '../types';

export const MAIN_NODE_VALUE = '__main__';
export const BUILTIN_NODE_VALUE = '__builtin__';
export const DIR_PREFIX = 'dir:';
export const FILE_PREFIX = 'file:';

type MutableFolder = {
  folders: Map<string, MutableFolder>;
  files: { name: string; file: Binary }[];
};

function toTreeNodes(folder: MutableFolder, prefix: string): TreeNodeData[] {
  const dirs: TreeNodeData[] = [...folder.folders]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([name, child]) => {
      const nextPrefix = `${prefix}${name}/`;
      return {
        value: `${DIR_PREFIX}${nextPrefix}`,
        label: name,
        children: toTreeNodes(child, nextPrefix),
      };
    });

  const leaves: TreeNodeData[] = folder.files
    .sort((a, b) => a.name.localeCompare(b.name))
    .map(({ name, file }) => ({
      value: `${FILE_PREFIX}${file.id}`,
      label: name,
    }));

  return [...dirs, ...leaves];
}

export function buildTreeData(files: Binary[]): TreeNodeData[] {
  const root: MutableFolder = { folders: new Map(), files: [] };
  for (const file of files) {
    const parts = file.path.split('/');
    const name = parts.pop() ?? file.name;
    let folder = root;
    for (const part of parts) {
      let next = folder.folders.get(part);
      if (!next) {
        next = { folders: new Map(), files: [] };
        folder.folders.set(part, next);
      }
      folder = next;
    }
    folder.files.push({ name, file });
  }

  return [
    { value: MAIN_NODE_VALUE, label: 'main.typ' },
    { value: BUILTIN_NODE_VALUE, label: 'builtin.typ' },
    ...toTreeNodes(root, ''),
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
