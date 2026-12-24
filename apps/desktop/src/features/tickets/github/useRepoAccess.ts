import { useEffect, useState } from 'react';
import { useCommand } from '@/lib/calls/useCommand';

/** Where giving Mesa access to more repos stands. */
type AccessStatus =
  | { step: 'idle' }
  | { step: 'waiting' }
  | { step: 'added'; repos: string[] }
  | { step: 'none' };

function statusOf(
  asked: { before: string[]; checked: boolean } | undefined,
  names: string[],
): AccessStatus {
  if (!asked) return { step: 'idle' };
  if (!asked.checked) return { step: 'waiting' };
  const added = names.filter((name) => !asked.before.includes(name));
  return added.length ? { step: 'added', repos: added } : { step: 'none' };
}

/**
 * The repos Mesa's GitHub App can read, and giving it access to more:
 * `start` as the person opens the app's installation page on GitHub, then, when they come
 * back to the window, the list reads again and says which repos are new (or that none are).
 */
export function useRepoAccess() {
  const repos = useCommand('tickets.repos');
  /** The repos there were as the person left for GitHub, and whether they were read again since. */
  const [asked, setAsked] = useState<{ before: string[]; checked: boolean }>();
  const names = (repos.data?.repos ?? []).map((r) => r.fullName);
  const waiting = asked !== undefined && !asked.checked;
  const { refresh } = repos;

  useEffect(() => {
    if (!waiting) return;
    const back = () =>
      void refresh().then(() => setAsked((last) => last && { ...last, checked: true }));
    window.addEventListener('focus', back);
    return () => window.removeEventListener('focus', back);
  }, [waiting, refresh]);

  return {
    repos: repos.data?.repos,
    install: repos.data?.install,
    status: statusOf(asked, names),
    /** The person is giving Mesa access on GitHub: what it reads now is what it read before. */
    start: () => setAsked({ before: names, checked: false }),
  };
}
