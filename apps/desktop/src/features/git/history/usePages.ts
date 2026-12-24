import type { GitGraphCommit } from '@mesa/core';
import { useRef } from 'react';
import { useResetState } from '@/lib/useResetState';

export type CommitPage = { commits: GitGraphCommit[]; more: boolean };

/** The commits of `first` and of the pages after it, each read once the one before was seen to its end. */
export function usePages(
  first: CommitPage | undefined,
  /** Tells one first page from another: the pages after an old one are dropped. */
  from: unknown,
  read: (skip: number) => Promise<CommitPage | undefined>,
) {
  const [rest, setRest] = useResetState<CommitPage | undefined>(undefined, from);
  const [failed, setFailed] = useResetState(false, from);
  const reading = useRef<unknown>(undefined);
  const shown = first?.commits ?? [];
  const known = new Set(shown.map(({ oid }) => oid));
  // A commit made since moves the pages by one: what both hold shows once.
  const commits = [...shown, ...(rest?.commits ?? []).filter(({ oid }) => !known.has(oid))];
  const next = async () => {
    if (reading.current === from) return;
    reading.current = from;
    setFailed(false);
    const page = await read(shown.length + (rest?.commits.length ?? 0));
    const current = reading.current === from;
    if (current) reading.current = undefined;
    if (!current) return;
    if (!page) return setFailed(true);
    setRest((last) => {
      const have = new Set((last?.commits ?? []).map(({ oid }) => oid));
      return {
        commits: [...(last?.commits ?? []), ...page.commits.filter(({ oid }) => !have.has(oid))],
        more: page.more,
      };
    });
  };
  return { commits, more: (rest ?? first)?.more ?? false, failed, next: () => void next() };
}
