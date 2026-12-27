import { startTransition, useActionState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { CloudFilters } from '@/lib/client/projects/logs';

/** Serialize local updates so a slow reply never drops a newer search. No history on disk. */
export function useRecentQueries(projects: string | undefined) {
  const call = useCall();
  const [history, record] = useActionState(
    async (last: { projects: string | undefined; recent: CloudFilters[] }, query: CloudFilters) => {
      const previous = last.projects === projects ? last.recent : [];
      const result = await call('logs.queries', [query, ...previous]);
      return result.ok ? { projects, recent: result.data.recent } : last;
    },
    { projects, recent: [] },
  );
  const remember = ({ text, severity, filter }: CloudFilters) => {
    if (text || severity || filter) startTransition(() => record({ text, severity, filter }));
  };
  return { recent: history.projects === projects ? history.recent : [], remember };
}
