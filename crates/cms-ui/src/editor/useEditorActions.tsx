import {
  type Dispatch,
  type ReactNode,
  type RefObject,
  type SetStateAction,
  type SubmitEvent,
  useState,
  useTransition,
} from 'react';
import { useConfirm } from '../components/ConfirmProvider';
import type { Mutation } from '../files/types';
import type { EditorData, LibraryData, Page } from '../types';
import { formParams, isSessionExpired, JSON_HEADERS, SessionEnded } from './helpers';
import { useFileActions } from './useFileActions';
import { useLibraryActions } from './useLibraryActions';

export type PendingAction = 'save' | 'publish' | 'unpublish' | 'file' | null;

export function useEditorActions({
  base,
  view,
  dirty,
  libraryOpen,
  formRef,
  leavingRef,
  setView,
  setOptimisticStatus,
  setFeedback,
  setPreview,
  setLibrary,
  setLibraryStatus,
  setSelected,
}: {
  base: string;
  view: EditorData;
  dirty: boolean;
  libraryOpen: boolean;
  formRef: RefObject<HTMLFormElement | null>;
  leavingRef: RefObject<boolean>;
  setView: Dispatch<SetStateAction<EditorData>>;
  setOptimisticStatus: (status: string) => void;
  setFeedback: (node: ReactNode) => void;
  setPreview: (html: string) => void;
  setLibrary: (data: LibraryData | null) => void;
  setLibraryStatus: (node: ReactNode) => void;
  setSelected: (id: string | null) => void;
}): {
  busy: boolean;
  pendingAction: PendingAction;
  refreshLibrary: (success?: string) => Promise<void>;
  mutate: Mutation;
  submit: (event: SubmitEvent<HTMLFormElement>) => void;
  uploadAndAttach: (file: File, virtualPath: string) => Promise<string | null>;
  saveFileContent: (id: string, content: string) => Promise<string | null>;
  moveFile: (id: string, virtualPath: string) => Promise<void>;
  detachFile: (id: string, name: string) => Promise<void>;
} {
  const [isPending, startTransition] = useTransition();
  const [pendingAction, setPendingAction] = useState<PendingAction>(null);
  const confirmDialog = useConfirm();

  const fileActions = useFileActions({
    base,
    revision: view.revision,
    isPending,
    startTransition,
    setPendingAction,
    setView,
    setFeedback,
    setSelected,
  });

  const { refreshLibrary, mutate } = useLibraryActions({
    base,
    revision: view.revision,
    libraryOpen,
    isPending,
    startTransition,
    setPendingAction,
    setView,
    setFeedback,
    setLibrary,
    setLibraryStatus,
  });

  function submit(event: SubmitEvent<HTMLFormElement>): void {
    event.preventDefault();
    if (isPending) return;
    const control = event.currentTarget;
    const submitter = (event.nativeEvent as globalThis.SubmitEvent).submitter;
    const values = formParams(new FormData(control, submitter));
    if (control === formRef.current && !values.has('action')) values.set('action', 'save');
    const actionKind: PendingAction =
      control !== formRef.current ? 'unpublish' : values.get('action') === 'publish' ? 'publish' : 'save';

    if (actionKind === 'unpublish' && dirty) return;

    void (async () => {
      if (actionKind === 'publish') {
        const ok = await confirmDialog({
          title: '記事を公開',
          message: 'この記事を公開しますか？',
          confirmLabel: '公開する',
        });
        if (!ok) return;
      } else if (actionKind === 'unpublish') {
        const ok = await confirmDialog({
          title: '記事を非公開にする',
          message: '公開ページと添付ファイルを非公開にしますか？',
          confirmLabel: '非公開にする',
          color: 'red',
        });
        if (!ok) return;
      }

      setPendingAction(actionKind);
      setFeedback(actionKind === 'publish' ? '公開処理中…' : actionKind === 'unpublish' ? '非公開化中…' : '保存中…');
      startTransition(async () => {
        setOptimisticStatus(
          actionKind === 'publish' ? '公開処理中…' : actionKind === 'unpublish' ? '非公開化中…' : '保存中…'
        );
        try {
          const response = await fetch(control === formRef.current ? base : `${base}/unpublish`, {
            method: 'POST',
            headers: JSON_HEADERS,
            body: values,
          });
          if (isSessionExpired(response)) {
            setFeedback(<SessionEnded />);
            return;
          }
          const result = (await response.json().catch(() => null)) as Page | null;
          if (result?.kind === 'editor') {
            setView(result);
            if (result.preview !== null) setPreview(result.preview);
            setFeedback(result.error ?? '');
            return;
          }
          if (response.redirected && response.ok) {
            leavingRef.current = true;
            location.assign(response.url);
            return;
          }
          if (result?.kind === 'conflict') {
            setFeedback('別の編集が保存されています。入力をコピーし、記事を開き直してください。');
          } else {
            setFeedback(
              result?.kind === 'error' ? result.message : '処理を完了できませんでした。入力は編集欄に残っています。'
            );
          }
        } catch {
          setFeedback('通信に失敗しました。入力は編集欄に残っています。');
        } finally {
          if (!leavingRef.current) setPendingAction(null);
        }
      });
    })();
  }

  return {
    busy: isPending,
    pendingAction,
    refreshLibrary,
    mutate,
    submit,
    ...fileActions,
  };
}
