import { useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';
import type { CloudFilters } from '@/lib/client/projects/logs';
import { useLogAgent } from '../useLogAgent';
import { type ClauseState, withClause, withoutClause } from './explorerQuery';
import { editedSearch, searchQuery } from './searchQuery';

/**
 * The query in the Explorer's bar beside `ran`, the one that ran: edited, run, written from words,
 * and with one clause more or less.
 */
export function useExplorerQuery(
  filters: CloudFilters,
  onFilters: (filters: CloudFilters) => void,
) {
  const { agent } = useLogAgent();
  const call = useCall();
  const toast = useToast();
  const active = searchQuery(filters);
  const [query, setQuery] = useState(active);
  const ran = filters.filter ?? '';
  // A query set from outside (a view, a chip, Ask about this) shows in the bar; only a change does,
  // so an edit not run yet survives the tab being hidden and shown again (Activity).
  const [written, setWritten] = useState(false);
  const [shownRan, setShownRan] = useState(active);
  if (active !== shownRan) {
    setShownRan(active);
    setQuery(active);
    setWritten(false);
  }
  const apply = (next: CloudFilters) => {
    setQuery(searchQuery(next));
    setWritten(false);
    onFilters(next);
  };
  const run = (next: string) => apply({ ...filters, filter: next.trim() || undefined });
  const runEditor = (next: string) =>
    apply(next === active ? filters : { ...filters, ...editedSearch(next, filters.filter) });
  const add = (clause: string, exclude = false) => run(withClause(ran, clause, exclude));
  // A clause the fields pane sets: in, excluded, or taken out, on its own line of the query that
  // ran (what the pane and the chips show), so an edit not run yet is not run with it.
  const setClause = (clause: string, state?: ClauseState) => {
    const rest = withoutClause(ran, clause);
    run(state ? withClause(rest, clause, state === 'out') : rest);
  };
  const edited = !written && query.trim() !== active.trim();
  /** Writes the query from the person's own words, for them to run. */
  const write = async (sentence: string) => {
    const found = await call('logs.query', { ...filters, agent, sentence });
    if (!found.ok) return toast(found.error.message);
    setQuery(searchQuery({ ...filters, filter: found.data.query }));
    setWritten(true);
  };
  return { query, setQuery, ran, written, edited, apply, run, runEditor, add, setClause, write };
}
