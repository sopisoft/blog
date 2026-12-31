import type { SubmitEvent } from 'react';
import type { Binary } from '../types';

export type Mutation = (
  event: SubmitEvent<HTMLFormElement>,
  kind: 'upload' | 'delete' | 'assign',
  confirmation?: string
) => void;

export type Folder = {
  folders: Map<string, Folder>;
  files: { name: string; file: Binary }[];
};

export function folderTree(files: Binary[]): Folder {
  const root: Folder = { folders: new Map(), files: [] };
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
  return root;
}
