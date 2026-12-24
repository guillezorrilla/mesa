import type { FilesFound } from '@mesa/core';
import { useEffect, useState } from 'react';
import { type CommandError, useCall } from '@/lib/calls/useCommand';

/** Where files are looked for: a project, in one of its checkouts. */
export type FilesPlace = { project: string; checkout?: string };

/** With fewer than this, the files git ignores are worth the longer look. */
const ENOUGH = 20;
/** And only once the typing stops: listing them can take seconds. */
const TYPING_MS = 250;

/**
 * The files that fit `query`, best first: at once without the ones git ignores, then with them where
 * few were found. What was found last stays until a newer query's answer, and an answer to an older
 * query is dropped. No `query` or no `place` finds nothing.
 */
export function useFoundFiles(place: FilesPlace | undefined, query: string | undefined) {
  const call = useCall();
  const { project, checkout } = place ?? {};
  const [found, setFound] = useState<{ query: string; data?: FilesFound; error?: CommandError }>();
  const off = project === undefined || query === undefined;
  useEffect(() => {
    if (off) return;
    let latest = true;
    let more: number | undefined;
    const find = async (skipIgnored: boolean) => {
      const result = await call('files.find', { project, checkout, query, skipIgnored });
      if (!latest) return undefined;
      // What the first look found stays when the longer one fails.
      if (result.ok || skipIgnored)
        setFound(result.ok ? { query, data: result.data } : { query, error: result.error });
      return result.ok ? result.data : undefined;
    };
    void find(true).then((first) => {
      if (query.trim() && first && first.hits.length < ENOUGH)
        more = window.setTimeout(() => void find(false), TYPING_MS);
    });
    return () => {
      latest = false;
      window.clearTimeout(more);
    };
  }, [off, project, checkout, query, call]);
  const shown = off ? undefined : found;
  return {
    hits: shown?.data?.hits ?? [],
    line: shown?.data?.line,
    error: shown?.error,
    /** The query that what is shown answers: the one before `query` until its own answer is here. */
    answered: shown?.query,
  };
}
