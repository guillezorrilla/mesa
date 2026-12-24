import { useEffect, useState } from 'react';
import { useLook } from '@/lib/calls/useCommand';

const EVERY_MS = 10_000;

/**
 * The branch a checkout is on now, looked at again now and then and as `moment` changes; undefined
 * until it is known, and with no branch. An agent switches it without telling Mesa.
 */
export function useCheckoutBranch(project?: string, checkout?: string, moment?: string) {
  const look = useLook();
  const [found, setFound] = useState<{ key: string; branch?: string }>();
  const key = `${project} ${checkout}`;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new moment is a reason to look again.
  useEffect(() => {
    if (!project) return;
    let over = false;
    const read = async () => {
      const result = await look('git.status', { project, checkout });
      if (over || !result.ok) return;
      setFound({ key: `${project} ${checkout}`, branch: result.data.branch ?? undefined });
    };
    const timer = window.setInterval(() => void read(), EVERY_MS);
    void read();
    return () => {
      over = true;
      window.clearInterval(timer);
    };
  }, [look, project, checkout, moment]);
  return found?.key === key ? found.branch : undefined;
}
