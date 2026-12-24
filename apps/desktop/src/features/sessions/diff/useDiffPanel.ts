import type { ListedNote } from '@mesa/core';
import { counted, DEFAULT_APPEARANCE, notesPrompt } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useMemo, useRef, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { diffFiles } from '@/features/git/diff/diffFiles';
import { useDiffView } from '@/features/git/diff/useDiffView';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useCommand } from '@/lib/calls/useCommand';
import { useDiffNotes } from './useDiffNotes';
import { useLineNotes } from './useLineNotes';

/**
 * The Session diff's state: the changes since the base, read again on a new session `state`, how
 * they are viewed, and the review notes on them.
 */
export function useDiffPanel(props: {
  sessionId: string;
  branch?: string;
  state: string;
  full?: boolean;
}) {
  // The ref picked to compare with; none: the session's own base (sessions.diff).
  const [base, setBase] = useState<string>();
  const changes = useCommand('sessions.diff', { id: props.sessionId, base });
  const data = changes.data;
  // The picked base, else the read's: it stays while a picked base is read, or fails.
  const shownBase = base ?? data?.base;
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const { state } = props;
  const seenState = useRef<string | undefined>(state);
  const readAgain = useEffectEvent(() => refresh());
  useEffect(() => {
    if (seenState.current !== undefined && state !== seenState.current) readAgain();
    seenState.current = state;
  }, [state]);
  // Hidden while another session is selected (SidePanels): showing it again reads anew
  // (useCommand), so a state it missed while hidden needs no read of its own.
  useEffect(
    () => () => {
      seenState.current = undefined;
    },
    [],
  );

  // Kept across renders, so a resize drag hands GitDiffRows the same rows and it skips the work.
  const files = useMemo(() => diffFiles(data?.rows ?? []), [data]);
  const view = useDiffView(files);
  const { file } = view;
  const full = Boolean(props.full);
  const [wasFull, setWasFull] = useState(false);
  if (full !== wasFull) {
    setWasFull(full);
    view.setLayout(full ? 'side-by-side' : 'inline');
  }
  const notes = useDiffNotes(props.sessionId);
  const lineNotes = useLineNotes(file?.path, file?.rows ?? [], notes);
  const [showNotes, setShowNotes] = useState(true);
  const [jump, setJump] = useState<ListedNote>();
  const { clipboard } = usePlatform();
  const toast = useToast();
  // A note picked in the list: its file opens, then, once it shows, the diff scrolls to it.
  useEffect(() => {
    if (!jump || file?.path !== jump.path) return;
    document.getElementById(`note-${jump.id}`)?.scrollIntoView({ block: 'center' });
    setJump(undefined);
  }, [jump, file]);
  const jumpTo = (note: ListedNote) => {
    // A note on a file this diff no longer has stays in the list only.
    if (!files.some((f) => f.path === note.path)) return;
    view.open(note.path);
    setJump(note);
  };
  const copyAll = async () => {
    try {
      await clipboard.write(notesPrompt(notes.notes));
      toast(`Copied ${counted(notes.notes.length, 'note')}`, 'confirmation');
    } catch (error) {
      toast(
        `Could not copy the notes: ${error instanceof Error ? error.message : String(error)}`,
        'alert',
      );
    }
  };
  // The notes are read with the diff, so a note whose lines changed shows it.
  const refresh = () => {
    void changes.refresh();
    void notes.refresh();
  };
  // The branch the diff read, as the board's may lag a move; the main checkout keeps its name.
  const label = props.branch ? (data?.branch ?? props.branch) : 'This checkout';
  const added = files.reduce((sum, each) => sum + each.added, 0);
  const removed = files.reduce((sum, each) => sum + each.removed, 0);
  return {
    changes,
    data,
    base: shownBase,
    setBase,
    label,
    files,
    view,
    file,
    added,
    removed,
    fontSize: appearance.diffFontSize,
    notes,
    lineNotes,
    showNotes,
    toggleNotes: () => setShowNotes(!showNotes),
    jumpTo,
    copyAll,
    refresh,
  };
}
