import { useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';
import type { CloudFilters } from '@/lib/client/projects/logs';
import { type ClauseState, withClause, withoutClause } from './explorerQuery';

/**
 * The query in the Explorer's bar beside `ran`, the one that ran: edited, run, written from words,
 * and with one clause more or less.
 */
export function useExplorerQuery(
  filters: CloudFilters,
  onFilters: (filters: CloudFilters) => void,
) {
  const call = useCall();
  const toast = useToast();
  const [query, setQuery] = useState(filters.filter ?? '');
  const ran = filters.filter ?? '';
  // A query set from outside (a view, a chip, Ask about this) shows in the bar; only a change does,
  // so an edit not run yet survives the tab being hidden and shown again (Activity).
  const [shownRan, setShownRan] = useState(ran);
  if (ran !== shownRan) {
    setShownRan(ran);
    setQuery(ran);
  }
  // A query written from the person's words waits in the bar, highlighted, until they run it.
  const [written, setWritten] = useState(false);
  const apply = (next: CloudFilters) => {
    setQuery(next.filter ?? '');
    setWritten(false);
    onFilters(next);
  };
  const run = (next: string) => apply({ ...filters, filter: next.trim() || undefined });
  const add = (clause: string, exclude = false) => run(withClause(query, clause, exclude));
  // A clause the fields pane sets: in, excluded, or taken out, on its own line of the query that
  // ran (what the pane and the chips show), so an edit not run yet is not run with it.
  const setClause = (clause: string, state?: ClauseState) => {
    const rest = withoutClause(ran, clause);
    run(state ? withClause(rest, clause, state === 'out') : rest);
  };
  const edited = !written && query.trim() !== ran.trim();
  /** Writes the query from the person's own words, for them to run. */
  const write = async (sentence: string) => {
    const found = await call('logs.query', { ...filters, sentence });
    if (!found.ok) return toast(found.error.message);
    setQuery(found.data.query);
    setWritten(true);
  };
  return { query, setQuery, ran, written, edited, apply, run, add, setClause, write };
}
