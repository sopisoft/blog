import { type RefObject, useEffect } from 'react';

export function useEditorShortcuts({
  dirty,
  busy,
  libraryOpen,
  leaving,
  onSave,
}: {
  dirty: boolean;
  busy: boolean;
  libraryOpen: boolean;
  leaving: RefObject<boolean>;
  onSave: () => void;
}): void {
  useEffect(() => {
    function beforeUnload(event: BeforeUnloadEvent): void {
      if (!leaving.current && (dirty || busy)) event.preventDefault();
    }
    function saveShortcut(event: KeyboardEvent): void {
      if ((event.ctrlKey || event.metaKey) && event.key === 's' && !libraryOpen) {
        event.preventDefault();
        onSave();
      }
    }
    window.addEventListener('beforeunload', beforeUnload);
    window.addEventListener('keydown', saveShortcut);
    return () => {
      window.removeEventListener('beforeunload', beforeUnload);
      window.removeEventListener('keydown', saveShortcut);
    };
  }, [dirty, busy, libraryOpen, leaving, onSave]);
}
