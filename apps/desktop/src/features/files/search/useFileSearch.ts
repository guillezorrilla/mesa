import type { FileSearch as Found } from '@mesa/core';
import { useEffect, useState } from 'react';
import { type CommandError, useCall } from '@/lib/calls/useCommand';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';

/** What Search is asked for: a text, a folder to search in, or neither to only take the keyboard. */
export type FileAsked = { query?: string; folder?: string };

const TYPING_MS = 250;

/** The scope as typed, with commas between: what to look in, and after a `!` what to leave out. */
function scopeOf(typed: string) {
  const parts = typed
    .split(',')
    .map((part) => part.trim())
    .filter(Boolean);
  return {
    within: parts.filter((part) => !part.startsWith('!')).join(',') || undefined,
    not:
      parts
        .filter((part) => part.startsWith('!'))
        .map((part) => part.slice(1))
        .join(',') || undefined,
  };
}

/**
 * The Search panel's words, flags and scope, and the lines they find once the typing stops. A newer
 * search ends the one still running, and what was found last shows until it answers.
 */
export function useFileSearch(props: { project: string; checkout?: string; asked?: FileAsked }) {
  const { project, checkout, asked } = props;
  const call = useCall();
  const [terms, setTerms] = useState({
    query: asked?.query ?? '',
    scope: asked?.folder ?? '',
    case: false,
    word: false,
    regex: false,
  });
  const [answered, setAnswered] = useState(asked);
  if (asked !== answered) {
    setAnswered(asked);
    setTerms({
      ...terms,
      query: asked?.query ?? terms.query,
      scope: asked?.folder ?? terms.scope,
    });
  }
  const settled = useDebouncedValue(terms, TYPING_MS);
  const [found, setFound] = useState<{ terms: typeof terms; data?: Found; error?: CommandError }>();
  useEffect(() => {
    if (!settled.query.trim()) return;
    let newest = true;
    const { scope, ...rest } = settled;
    // A newer search of the same files ends the one still running under this name.
    const latest = `search:${project}:${checkout ?? ''}`;
    void call('files.search', { project, checkout, ...rest, ...scopeOf(scope), latest }).then(
      (result) => {
        if (!newest) return;
        setFound(
          result.ok
            ? { terms: settled, data: result.data }
            : { terms: settled, error: result.error },
        );
      },
    );
    return () => {
      newest = false;
    };
  }, [settled, project, checkout, call]);
  const blank = !terms.query.trim();
  const shown = blank ? undefined : found;
  return {
    terms,
    change: (next: Partial<typeof terms>) => setTerms({ ...terms, ...next }),
    found: shown?.data,
    error: shown?.error?.message,
    /** The scope that what is found was looked for in. */
    foundIn: shown?.terms.scope.trim(),
    searching: !blank && shown?.terms !== terms,
  };
}
export type FileSearchState = ReturnType<typeof useFileSearch>;
