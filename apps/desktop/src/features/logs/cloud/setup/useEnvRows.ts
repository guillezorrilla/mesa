import { joinEnvs } from '@mesa/core/browser';
import { useState } from 'react';
import { useOptional } from '@/lib/calls/useCommand';
import type { EnvRow } from '../types';
import { mergeSuggestions } from './mergeSuggestions';

/**
 * The env rows of the setup and of Edit envs (CONTEXT.md, Cloud Logs): `kept` envs, then the
 * suggestions for `projects` (envSuggestions) merged in as they arrive. A kept env that is
 * suggestions joined comes back as those rows, checked; without `kept` (a first setup) the
 * guessed names start checked. `envs` is what Save writes (joinEnvs).
 */
export function useEnvRows(projects: string[], kept?: Record<string, string>) {
  const [rows, setRows] = useState<EnvRow[]>(
    Object.entries(kept ?? {}).map(([name, filter]) => ({ name, filter, on: true })),
  );
  const suggested = useOptional('logs.gcpEnvs', { projects });
  const first = !kept;
  // New suggestions keep the rows already edited; one a custom env already holds is left out.
  const suggestions = suggested.data?.suggestions;
  const [merged, setMerged] = useState<typeof suggestions>();
  if (suggestions && suggestions !== merged) {
    setMerged(suggestions);
    setRows(mergeSuggestions(rows, suggestions, first));
  }
  return { rows, setRows, suggested, envs: joinEnvs(rows.filter((row) => row.on)) };
}
