import { useEffect, useEffectEvent, useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useFilePanes } from './browse/useFilePanes';
import type { FileAsked } from './browse/useFileSearch';
import { useOpenFile } from './useOpenFile';
import { useUnloadGuard } from './useUnloadGuard';

type Pending =
  | { kind: 'open'; path: string; line?: number; source?: boolean }
  | { kind: 'link'; checkout: string; path: string; line: number }
  | { kind: 'checkout'; path: string }
  | { kind: 'close' }
  | { kind: 'reload' };

export type FilesTabProps = {
  project: string;
  onDirtyChange: (dirty: boolean) => void;
  target?: { checkout: string; path: string; line: number };
};

/**
 * What the Files tab shows: its checkout, side pane, open file and dialog. It guards the open file's
 * unsaved draft (useOpenFile): every navigation that would drop the draft asks first.
 */
export function useFilesTab(props: FilesTabProps) {
  const [checkout, setCheckout] = useState('');
  const { pane, setPane, focusPane, goToInput, searchInput } = useFilePanes();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [dialog, setDialog] = useState<'rename' | 'delete' | 'discard'>();
  const [pending, setPending] = useState<Pending>();
  const { acting, act } = useAct();
  // Raised by a write from here, so the tree reads again.
  const [writes, setWrites] = useState(0);
  // What the tree asked Search for; each time counts, so Search starts over on it.
  const [asked, setAsked] = useState<FileAsked & { times: number }>();
  const file = useOpenFile({
    project: props.project,
    checkout,
    refresh: async () => setWrites((last) => last + 1),
    onWritten: () => setDialog(undefined),
  });
  const { dirty } = file;
  const tellDirty = useEffectEvent(props.onDirtyChange);
  useEffect(() => tellDirty(dirty), [dirty]);
  useUnloadGuard(dirty);
  const request = (next: Pending) => {
    if (dirty) {
      setPending(next);
      setDialog('discard');
      return;
    }
    void perform(next);
  };
  const perform = async (next: Pending) => {
    setDialog(undefined);
    setPending(undefined);
    if (next.kind === 'open') await file.load(next.path, next);
    if (next.kind === 'link') {
      setCheckout(next.checkout);
      await file.load(next.path, next);
    }
    if (next.kind === 'checkout') {
      file.close();
      setCheckout(next.path);
    }
    if (next.kind === 'close') file.close();
    if (next.kind === 'reload') await file.reload();
  };
  const follow = useEffectEvent((target: NonNullable<FilesTabProps['target']>) =>
    request({ kind: 'link', ...target }),
  );
  useEffect(() => {
    if (props.target) follow(props.target);
  }, [props.target]);
  return {
    checkout,
    pane,
    setPane,
    focusPane,
    goToInput,
    searchInput,
    settingsOpen,
    toggleSettings: () => setSettingsOpen((last) => !last),
    dialog,
    setDialog,
    writes,
    asked,
    /** Shows Search on what the tree asks for. */
    search: (next: FileAsked) => {
      setAsked((last) => ({ ...next, times: (last?.times ?? 0) + 1 }));
      focusPane('search');
    },
    file,
    acting,
    act,
    request,
    discard: {
      cancel: () => {
        setDialog(undefined);
        setPending(undefined);
      },
      confirm: () => {
        if (pending) void perform(pending);
      },
    },
  };
}
