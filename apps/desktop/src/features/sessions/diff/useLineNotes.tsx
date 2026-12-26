import type { DiffRow, ListedNote } from '@mesa/core';
import { type ReactNode, useState } from 'react';
import type { LineSlots } from '@/features/git/diff/GitDiffRows';
import { NoteField } from '@/features/git/diff/notes/NoteField';
import { endsOf, useLinePick } from '@/features/git/diff/notes/useLinePick';
import { NoteCard } from './NoteCard';
import { noteLabel } from './noteLabel';
import type { DiffNotes } from './useDiffNotes';

type Draft = { line: number; end: number };

/**
 * One file's notes on the Session diff: a + in the gutter of every line on the new side (a click
 * writes a note on it, a drag over several on all of them; on a focused +, `c` does, arrows move
 * and Shift with them marks several), each saved note under its last line, and above the lines
 * its file notes and those whose lines are gone or not in this diff.
 */
export function useLineNotes(path: string, rows: DiffRow[], notes: DiffNotes) {
  const [draft, setDraft] = useState<Draft>();
  const gutter = useLinePick({
    name: (n) => `Add note on line ${n}`,
    title: 'Add note (c; drag or Shift+arrows for several lines)',
    onPick: (span) => {
      const { first, last } = endsOf(span);
      setDraft({ line: first, end: last });
    },
  });

  const shown = new Set(rows.flatMap((r) => (r.kind !== 'meta' && r.newLine ? [r.newLine] : [])));
  const mine = notes.notes.filter((n) => n.path === path);
  const placed = (n: ListedNote) => n.line > 0 && !n.stale && shown.has(n.end);
  const card = (note: ListedNote) => (
    <NoteCard
      key={note.id}
      note={note}
      busy={notes.acting}
      nameOf={notes.nameOf}
      onEdit={(text) => notes.edit(note, text)}
      onDelete={() => void notes.remove(note)}
      onResolve={() => void notes.resolve(note)}
    />
  );
  const field = (at: Draft) => (
    <NoteField
      name={`Note on ${noteLabel(at).toLowerCase()}`}
      label={noteLabel(at)}
      placeholder="Note for the agent"
      busy={notes.acting}
      onCancel={() => setDraft(undefined)}
      onSave={(text) =>
        void notes.add(path, at.line, at.end, text).then(
          // Only this draft closes: another opened meanwhile stays.
          (ok) => ok && setDraft((current) => (current === at ? undefined : current)),
        )
      }
    />
  );
  const slots: LineSlots = {
    held: ({ newLine: n }) =>
      n !== undefined && (draft?.end === n || mine.some((note) => placed(note) && note.end === n)),
    gutter,
    below: ({ newLine: n }) => {
      const here = mine.filter((note) => placed(note) && note.end === n);
      const writing = draft && draft.line > 0 && draft.end === n;
      if (!here.length && !writing) return null;
      return (
        <div className="px-3 font-sans">
          {here.map(card)}
          {writing && field(draft)}
        </div>
      );
    },
  };
  const loose = mine.filter((n) => !placed(n));
  const before: ReactNode =
    loose.length || draft?.line === 0 ? (
      <div className="mb-2">
        {loose.map(card)}
        {draft?.line === 0 && field(draft)}
      </div>
    ) : null;
  return { slots, before, addFileNote: () => setDraft({ line: 0, end: 0 }) };
}
