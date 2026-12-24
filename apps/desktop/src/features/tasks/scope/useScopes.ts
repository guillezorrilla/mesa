import type { ProviderId, TrackerScopes } from '@mesa/core';
import { useState } from 'react';
import { TRACKERS } from '@/features/tickets/tracker/trackers';
import { useCommand } from '@/lib/calls/useCommand';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';

/**
 * The scopes a picker lists, each tracker's or those in scope `within`, with what `search` finds in
 * Jira past the ones it lists, and a `note` on what is being read, is missing or failed.
 */
export function useScopes(ask: { tracker?: ProviderId; within?: string }) {
  const [typed, search] = useState('');
  const words = useDebouncedValue(typed.trim());
  const listed = useCommand('tickets.scopes', ask);
  const cut = listed.data?.trackers.filter((entry) => entry.more) ?? [];
  // Jira's projects and boards are searched there; a board's sprints are not.
  const searched = (entry: TrackerScopes) =>
    entry.tracker === 'jira' && !ask.within?.includes('/board/');
  const looks = words !== '' && cut.some(searched);
  const found = useCommand('tickets.scopes', looks ? { ...ask, search: words } : ask);
  const trackers: TrackerScopes[] = (listed.data?.trackers ?? []).map((entry) => {
    const more = looks ? found.data?.trackers.find((each) => each.tracker === entry.tracker) : null;
    const known = new Set(entry.scopes.map((scope) => scope.id));
    const others = more?.scopes.filter((scope) => !known.has(scope.id)) ?? [];
    const error = entry.error ?? more?.error;
    return { ...entry, ...(error ? { error } : {}), scopes: [...entry.scopes, ...others] };
  });
  const notes = !listed.data
    ? [listed.error?.message ?? 'Reading...']
    : looks && !found.data
      ? [found.error ? `Jira: ${found.error.message}` : 'Searching Jira...']
      : [
          ...trackers.flatMap(({ tracker, error }) =>
            error ? [`${TRACKERS[tracker].short}: ${error}`] : [],
          ),
          ...(words
            ? []
            : cut.map((entry) =>
                searched(entry)
                  ? 'Jira has more: search to find one.'
                  : `${TRACKERS[entry.tracker].short} has more than these.`,
              )),
        ];
  return { trackers, note: notes.join(' '), search };
}
