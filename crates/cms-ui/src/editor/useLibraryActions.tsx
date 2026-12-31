import { type Dispatch, type ReactNode, type SetStateAction, type TransitionStartFunction, useRef } from 'react';
import { useConfirm } from '../components/ConfirmProvider';
import type { Mutation } from '../files/types';
import type { BinaryUpdate, EditorData, LibraryData } from '../types';
import { formParams, isSessionExpired, JSON_HEADERS, SessionEnded } from './helpers';
import type { PendingAction } from './useEditorActions';

export function useLibraryActions({
  base,
  revision,
  libraryOpen,
  isPending,
  startTransition,
  setPendingAction,
  setView,
  setFeedback,
  setLibrary,
  setLibraryStatus,
}: {
  base: string;
  revision: string;
  libraryOpen: boolean;
  isPending: boolean;
  startTransition: TransitionStartFunction;
  setPendingAction: (action: PendingAction) => void;
  setView: Dispatch<SetStateAction<EditorData>>;
  setFeedback: (node: ReactNode) => void;
  setLibrary: (data: LibraryData | null) => void;
  setLibraryStatus: (node: ReactNode) => void;
}): {
  refreshLibrary: (success?: string) => Promise<void>;
  mutate: Mutation;
} {
  const confirmDialog = useConfirm();
  const libraryRequest = useRef<AbortController>(null);

  async function refreshLibrary(success = ''): Promise<void> {
    libraryRequest.current?.abort();
    const controller = new AbortController();
    libraryRequest.current = controller;
    setLibraryStatus('読み込み中…');
    try {
      const response = await fetch(`${base}/library`, { headers: JSON_HEADERS, signal: controller.signal });
      if (controller.signal.aborted) return;
      if (isSessionExpired(response)) {
        setLibraryStatus(<SessionEnded />);
        return;
      }
      if (!response.ok) throw new Error('Library request failed');
      const result = (await response.json()) as LibraryData;
      if (!controller.signal.aborted) {
        setLibrary(result);
        setLibraryStatus(success);
      }
    } catch {
      if (!controller.signal.aborted) setLibraryStatus('バイナリ一覧を読み込めませんでした。');
    }
  }

  const mutate: Mutation = (event, kind, confirmation) => {
    event.preventDefault();
    if (isPending) return;
    const control = event.currentTarget;
    const inLibrary = Boolean(control.closest('[data-library]'));
    const report = inLibrary ? setLibraryStatus : setFeedback;
    const fields = new FormData(control);
    fields.set('revision', revision);
    // The upload endpoint accepts exactly one multipart field.
    if (kind === 'upload') fields.delete('revision');

    void (async () => {
      if (confirmation) {
        const ok = await confirmDialog({
          title: kind === 'delete' ? 'ファイルを削除' : '確認',
          message: confirmation,
          confirmLabel: kind === 'delete' ? '削除する' : '解除する',
          color: 'red',
        });
        if (!ok) return;
      }

      setPendingAction('file');
      report('処理中…');
      startTransition(async () => {
        try {
          const response = await fetch(control.action, {
            method: 'POST',
            headers: JSON_HEADERS,
            body: kind === 'upload' ? fields : formParams(fields),
          });
          if (isSessionExpired(response)) {
            report(<SessionEnded />);
            return;
          }
          if (!response.ok) {
            const result = (await response.json().catch(() => null)) as { message?: string } | null;
            report(result?.message ?? 'ファイルを更新できませんでした。');
            return;
          }
          if (kind === 'assign') {
            const update = (await response.json()) as BinaryUpdate;
            setView((current) => ({
              ...current,
              revision: update.revision,
              status: update.status,
              history: update.history,
              media: update.files,
            }));
          }
          if (kind === 'upload') control.reset();
          const success =
            kind === 'delete' && response.status === 202
              ? '一覧から削除しました。実ファイルの削除は次回起動時に再試行します。'
              : kind === 'delete'
                ? 'ファイルを削除しました。'
                : kind === 'upload'
                  ? '一覧に追加しました。'
                  : 'ファイルツリーを更新しました。';
          if (libraryOpen) await refreshLibrary(inLibrary ? success : '');
          if (!inLibrary || !libraryOpen) report(success);
        } catch {
          report('ファイルの更新を確認できませんでした。原稿は編集欄に残っています。');
        } finally {
          setPendingAction(null);
        }
      });
    })();
  };

  return { refreshLibrary, mutate };
}
