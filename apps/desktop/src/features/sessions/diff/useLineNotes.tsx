import type { DiffRow, ListedNote } from '@mesa/core';
import { Plus } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, useEffect, useState } from 'react';
import type { LineSlots } from '@/features/git/diff/GitDiffRows';
import { cn } from '@/lib/utils';
import { NoteCard } from './NoteCard';
import { NoteField } from './NoteField';
import { noteLabel } from './noteLabel';
import type { DiffNotes } from './useDiffNotes';

type Drag = { from: number; to: number };
type Draft = { line: number; end: number };

/** The lines a drag covers, first to last, whichever way it went. */
const spanOf = (drag: Drag) => ({
  line: Math.min(drag.from, drag.to),
  end: Math.max(drag.from, drag.to),
});

/** The + of the line `step` lines from `from`'s, in the order the diff shows them. */
function lineBeside(from: HTMLElement, step: number) {
  const all = [
    ...(from.closest('[data-testid$="-diff"]')?.querySelectorAll<HTMLElement>('[data-note-line]') ??
      []),
  ];
  return all[all.indexOf(from) + step];
}

/**
 * One file's notes on the Session diff: a + in the gutter of every line on the new side (a click
 * writes a note on it, a drag over several on all of them; on a focused +, `c` does, arrows move
 * and Shift with them marks several), each saved note under its last line, and above the lines
 * its file notes and those whose lines are gone or not in this diff.
 */
export function useLineNotes(path: string, rows: DiffRow[], notes: DiffNotes) {
  const [draft, setDraft] = useState<Draft>();
  const [drag, setDrag] = useState<Drag>();
  // Lines marked from the keyboard (Shift with an arrow), which `c` writes a note on.
  const [mark, setMark] = useState<Drag>();
  // Write where the drag ended, when it ends anywhere.
  useEffect(() => {
    if (!drag) return;
    const end = () => {
      setDraft(spanOf(drag));
      setDrag(undefined);
    };
    window.addEventListener('pointerup', end);
    return () => window.removeEventListener('pointerup', end);
  }, [drag]);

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
      label={noteLabel(at)}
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
  // shortcut: a note drag re-renders every line it crosses; a range highlight in CSS would spare
  // that if a large diff lags.
  const marked = drag ?? mark;
  const range = marked && spanOf(marked);
  const onKey = (n: number) => (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (event.key === 'c') {
      event.preventDefault();
      // A mark counts only on the line it ends on: focus moved since by Tab or a click drops it.
      setDraft(spanOf(mark?.to === n ? mark : { from: n, to: n }));
      setMark(undefined);
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      const next = lineBeside(event.currentTarget, event.key === 'ArrowDown' ? 1 : -1);
      if (!next) return;
      event.preventDefault();
      next.focus();
      const to = Number(next.dataset.noteLine);
      setMark(event.shiftKey ? { from: mark?.from ?? n, to } : undefined);
    } else if (event.key === 'Escape' && mark) {
      event.stopPropagation();
      setMark(undefined);
    }
  };
  const slots: LineSlots = {
    held: ({ newLine: n }) =>
      n !== undefined && (draft?.end === n || mine.some((note) => placed(note) && note.end === n)),
    gutter: ({ newLine: n }) =>
      n !== undefined && (
        <span
          className={cn(
            'absolute inset-y-0 left-0 flex items-center',
            range && n >= range.line && n <= range.end && 'right-0 bg-state-working/20',
          )}
          onPointerOver={() => drag && drag.to !== n && setDrag({ ...drag, to: n })}
        >
          <button
            type="button"
            aria-label={`Add note on line ${n}`}
            title="Add note (c; drag or Shift+arrows for several lines)"
            data-note-line={n}
            onKeyDown={onKey(n)}
            className="ml-0.5 grid size-4 place-items-center rounded-sm bg-state-working text-background opacity-0 group-hover/line:opacity-100 focus-visible:opacity-100"
            onPointerDown={(event) => {
              event.preventDefault();
              setDrag({ from: n, to: n });
            }}
            // A keyboard press, or a click the drag listener missed: this line, or the drag.
            onClick={() => {
              setDraft(spanOf(drag ?? { from: n, to: n }));
              setDrag(undefined);
            }}
          >
            <Plus aria-hidden className="size-3" />
          </button>
        </span>
      ),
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
