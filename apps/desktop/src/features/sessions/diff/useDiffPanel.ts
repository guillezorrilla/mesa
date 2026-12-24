import type { ListedNote } from '@mesa/core';
import { counted, DEFAULT_APPEARANCE, notesPrompt } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { type DiffFile, diffFiles, pathsOf } from '@/features/git/diff/diffFiles';
import { useDiffLook } from '@/features/git/diff/look/useDiffLook';
import { useDiffStack } from '@/features/git/diff/stack/useDiffStack';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { useDiffNotes } from './useDiffNotes';

/**
 * The state of a session's changes: those since the base, read again on a new session `state`, how
 * they are viewed, and the review notes on them.
 */
export function useDiffPanel(props: {
  sessionId: string;
  project: string;
  checkout?: string | undefined;
  branch?: string;
  state: string;
}) {
  const { sessionId, project, checkout, state } = props;
  // The ref picked to compare with; none: the session's own base (sessions.diff).
  const [base, setBase] = useState<string>();
  const { look, change: changeLook } = useDiffLook();
  const { ignoreSpace } = look;
  const changes = useCommand('sessions.diff', {
    id: sessionId,
    base,
    full: !look.collapse,
    ignoreSpace,
  });
  const data = changes.data;
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const seenState = useRef<string | undefined>(state);
  const notes = useDiffNotes(sessionId);
  // The notes are read with the diff, so a note whose lines changed shows it. Declared before what
  // calls it, or the React Compiler skips this hook and every render colours the whole diff again.
  const refresh = () => {
    void changes.refresh();
    void notes.refresh();
  };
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

  const files = diffFiles(data?.rows ?? []);
  const stack = useDiffStack(files, `session:${sessionId}`);
  const { clipboard } = usePlatform();
  const toast = useToast();
  const run = useRun();
  const jumpTo = (note: ListedNote) => {
    // A note on a file this diff no longer has stays in the list only.
    if (!files.some((file) => file.path === note.path)) return;
    stack.show(note.path, note.end);
    document.getElementById(`note-${note.id}`)?.scrollIntoView({ block: 'center' });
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
  return {
    changes,
    data,
    // The picked base, else the read's: it stays while a picked base is read, or fails.
    base: base ?? data?.base,
    setBase,
    // The branch the diff read, as the board's may lag a move; the main checkout keeps its name.
    label: props.branch ? (data?.branch ?? props.branch) : 'This checkout',
    look,
    changeLook,
    stack,
    added: files.reduce((sum, each) => sum + each.added, 0),
    removed: files.reduce((sum, each) => sum + each.removed, 0),
    fontSize: appearance.diffFontSize,
    /** Where a changed image is before and after: the base, and the disk. */
    imageOf: () => ({ project, checkout, before: data?.mergeBase ?? 'HEAD' }),
    readWhole: async (file: DiffFile) =>
      (
        await run('git.diff', {
          project,
          checkout,
          base: data?.mergeBase,
          paths: pathsOf(file),
          full: true,
          ignoreSpace,
        })
      )?.rows,
    notes,
    jumpTo,
    copyAll,
    refresh,
  };
}

export type DiffPanelState = ReturnType<typeof useDiffPanel>;
