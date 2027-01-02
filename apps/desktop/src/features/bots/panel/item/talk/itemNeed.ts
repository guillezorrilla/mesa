import type { ItemNeed } from '@mesa/core';

/** What of an item's need is its own: its id, the session that asks, and since when it waits. */
export function needOf(need: ItemNeed): { id: string; by?: string; at?: string } {
  switch (need.kind) {
    case 'gate':
      return { id: need.gate.id, by: need.gate.by, at: need.gate.at };
    case 'question':
      return { id: need.question.id, by: need.question.child, at: need.question.at };
    case 'prompt':
      // Since when is its session's to say.
      return { id: need.session, by: need.session };
    case 'handed':
      return { id: `handed:${need.at}`, by: need.by ?? undefined, at: need.at };
  }
}
