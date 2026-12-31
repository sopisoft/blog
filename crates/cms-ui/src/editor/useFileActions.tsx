import type { Dispatch, ReactNode, SetStateAction, TransitionStartFunction } from 'react';
import { useConfirm } from '../components/ConfirmProvider';
import type { BinaryUpdate, EditorData } from '../types';
import { postJson, SessionEnded } from './helpers';
import type { PendingAction } from './useEditorActions';

function applyBinaryUpdate(setView: Dispatch<SetStateAction<EditorData>>, update: BinaryUpdate): void {
  setView((current) => ({
    ...current,
    revision: update.revision,
    status: update.status,
    history: update.history,
    media: update.files,
  }));
}

export function useFileActions({
  base,
  revision,
  isPending,
  startTransition,
  setPendingAction,
  setView,
  setFeedback,
  setSelected,
}: {
  base: string;
  revision: string;
  isPending: boolean;
  startTransition: TransitionStartFunction;
  setPendingAction: (action: PendingAction) => void;
  setView: Dispatch<SetStateAction<EditorData>>;
  setFeedback: (node: ReactNode) => void;
  setSelected: (id: string | null) => void;
}): {
  uploadAndAttach: (file: File, virtualPath: string) => Promise<string | null>;
  saveFileContent: (id: string, content: string) => Promise<string | null>;
  moveFile: (id: string, virtualPath: string) => Promise<void>;
  detachFile: (id: string, name: string) => Promise<void>;
} {
  const confirmDialog = useConfirm();

  function runTransition<T>(
    action: PendingAction,
    pendingMessage: string,
    fallbackValue: T,
    work: () => Promise<T>
  ): Promise<T> {
    if (isPending) return Promise.resolve(fallbackValue);
    setPendingAction(action);
    setFeedback(pendingMessage);
    return new Promise<T>((resolve) => {
      startTransition(async () => {
        let result = fallbackValue;
        try {
          result = await work();
        } finally {
          setPendingAction(null);
          resolve(result);
        }
      });
    });
  }

  function uploadAndAttach(file: File, virtualPath: string): Promise<string | null> {
    return runTransition<string | null>('file', 'ファイルを追加中…', null, async () => {
      try {
        const uploadBody = new FormData();
        uploadBody.append('file', file);
        const uploaded = await postJson<{ id: string }>(
          `${base}/library/upload`,
          uploadBody,
          'ファイルをアップロードできませんでした。'
        );
        if (!uploaded.ok) {
          setFeedback('expired' in uploaded ? <SessionEnded /> : uploaded.message);
          return null;
        }
        const attached = await postJson<BinaryUpdate>(
          `${base}/library/${uploaded.data.id}/add`,
          new URLSearchParams({ revision, path: virtualPath }),
          '記事にファイルを追加できませんでした。'
        );
        if (!attached.ok) {
          setFeedback('expired' in attached ? <SessionEnded /> : attached.message);
          return null;
        }
        applyBinaryUpdate(setView, attached.data);
        setSelected(uploaded.data.id);
        setFeedback(`${virtualPath} を追加しました。`);
        return uploaded.data.id;
      } catch {
        setFeedback('ファイルの追加を確認できませんでした。');
        return null;
      }
    });
  }

  function saveFileContent(id: string, content: string): Promise<string | null> {
    return runTransition<string | null>('save', 'ファイルを保存中…', null, async () => {
      try {
        const saved = await postJson<BinaryUpdate & { id: string }>(
          `${base}/media/${id}/content`,
          new URLSearchParams({ revision, content }),
          'ファイルを保存できませんでした。'
        );
        if (!saved.ok) {
          setFeedback('expired' in saved ? <SessionEnded /> : saved.message);
          return null;
        }
        applyBinaryUpdate(setView, saved.data);
        setSelected(saved.data.id);
        setFeedback('ファイルを保存しました。');
        return saved.data.id;
      } catch {
        setFeedback('ファイルの保存を確認できませんでした。');
        return null;
      }
    });
  }

  function moveFile(id: string, virtualPath: string): Promise<void> {
    return runTransition<void>('file', 'パスを変更中…', undefined, async () => {
      try {
        const moved = await postJson<BinaryUpdate>(
          `${base}/media/${id}/move`,
          new URLSearchParams({ revision, path: virtualPath }),
          'パスを変更できませんでした。'
        );
        if (!moved.ok) {
          setFeedback('expired' in moved ? <SessionEnded /> : moved.message);
          return;
        }
        applyBinaryUpdate(setView, moved.data);
        setFeedback(`${virtualPath} に変更しました。`);
      } catch {
        setFeedback('パスの変更を確認できませんでした。');
      }
    });
  }

  async function detachFile(id: string, name: string): Promise<void> {
    if (isPending) return;
    const ok = await confirmDialog({
      title: '参照を解除',
      message: `「${name}」の参照をこの記事から外しますか？`,
      confirmLabel: '解除する',
      color: 'red',
    });
    if (!ok) return;
    await runTransition<void>('file', '参照を解除中…', undefined, async () => {
      try {
        const detached = await postJson<BinaryUpdate>(
          `${base}/media/${id}/remove`,
          new URLSearchParams({ revision }),
          '参照を解除できませんでした。'
        );
        if (!detached.ok) {
          setFeedback('expired' in detached ? <SessionEnded /> : detached.message);
          return;
        }
        applyBinaryUpdate(setView, detached.data);
        setSelected(null);
        setFeedback('ファイルツリーを更新しました。');
      } catch {
        setFeedback('ファイルの更新を確認できませんでした。');
      }
    });
  }

  return { uploadAndAttach, saveFileContent, moveFile, detachFile };
}
