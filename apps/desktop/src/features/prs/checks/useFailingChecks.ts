import { useEffect, useState } from 'react';
import { useLook } from '@/lib/calls/useCommand';

const EVERY_MS = 60_000;

/**
 * Whether a check fails on `branch`'s pull request, looked at now and then while the Checks panel is
 * not `shown`. A project it cannot be read for (no origin, no sign-in) is asked once: the panel says why.
 */
export function useFailingChecks(project?: string, branch?: string, shown?: boolean) {
  const look = useLook();
  const [failing, setFailing] = useState<string>();
  const key = project && branch && `${project} ${branch}`;
  useEffect(() => {
    if (!project || !branch || shown) return;
    let over = false;
    const read = async () => {
      const result = await look('prs.checks', { project, branch });
      if (over) return;
      if (!result.ok) window.clearInterval(timer);
      const fails = result.ok && result.data.state === 'failing';
      setFailing(fails ? `${project} ${branch}` : undefined);
    };
    const timer = window.setInterval(() => void read(), EVERY_MS);
    void read();
    return () => {
      over = true;
      window.clearInterval(timer);
    };
  }, [look, project, branch, shown]);
  return key !== undefined && failing === key;
}
