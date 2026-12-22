import type { MoveUnit } from '@mesa/core';
import { counted } from '@mesa/core/browser';

export const MOVE_STEPS = ['Choose', 'Check', 'Copied'] as const;

const KINDS: Record<string, string> = {
  project: 'project',
  session: 'session',
  note: 'note',
  import: 'imported item',
  receipt: 'Receipt',
  bot: 'bot',
  automation: 'Automation',
  prompt: 'saved prompt',
  tasks: 'task list',
  tickets: 'ticket setting',
  vault: 'other vault file',
};

const kindName = (kind: string) => KINDS[kind] ?? kind;

/** The kind at the start of a line: "Saved prompt". */
export const kindTitle = (kind: string) => {
  const name = kindName(kind);
  return name.charAt(0).toUpperCase() + name.slice(1);
};

/** How many of each kind, in the order of KINDS: "73 notes". */
export function kindCounts(units: readonly MoveUnit[]) {
  const kinds = [...new Set([...Object.keys(KINDS), ...units.map((unit) => unit.kind)])];
  return kinds.flatMap((kind) => {
    const count = units.filter((unit) => unit.kind === kind).length;
    return count ? [counted(count, kindName(kind))] : [];
  });
}
