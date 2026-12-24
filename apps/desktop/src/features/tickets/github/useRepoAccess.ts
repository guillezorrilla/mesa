import { useEffect, useState } from 'react';
import { useCommand } from '@/lib/calls/useCommand';

/** Where giving Mesa access to more repos stands. */
type AccessStatus =
  | { step: 'idle' }
  | { step: 'waiting'; before: string[] }
  | { step: 'added'; repos: string[] }
  | { step: 'none' };

/**
 * The repos Mesa's GitHub App can read, and giving it access to more:
 * `start` as the person opens the app's installation page on GitHub, then, when they come
 * back to the window, the list reads again and says which repos are new (or that none are).
 */
export function useRepoAccess() {
  const repos = useCommand('tickets.repos');
  const [status, setStatus] = useState<AccessStatus>({ step: 'idle' });
  // Read again since the person came back.
  const [checked, setChecked] = useState(false);
  const names = (repos.data?.repos ?? []).map((r) => r.fullName);
  const waiting = status.step === 'waiting';
  const { refresh } = repos;

  useEffect(() => {
    if (!waiting) return;
    const back = () => void refresh().then(() => setChecked(true));
    window.addEventListener('focus', back);
    return () => window.removeEventListener('focus', back);
  }, [waiting, refresh]);

  // The last read of the check says it once: a later read of the list changes nothing.
  if (checked && !repos.busy) {
    setChecked(false);
    if (status.step === 'waiting') {
      const added = names.filter((name) => !status.before.includes(name));
      setStatus(added.length ? { step: 'added', repos: added } : { step: 'none' });
    }
  }

  return {
    repos: repos.data?.repos,
    install: repos.data?.install,
    status,
    /** The person is giving Mesa access on GitHub: what it reads now is what it read before. */
    start: () => setStatus({ step: 'waiting', before: names }),
  };
}
