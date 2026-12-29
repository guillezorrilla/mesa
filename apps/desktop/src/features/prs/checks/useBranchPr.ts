import type { PrChecks } from '@mesa/core';
import { useEffect, useState } from 'react';
import { PASSING, useLook } from '@/lib/calls/useCommand';

const EVERY_MS = 60_000;

/** A branch's open pull request at a glance: its number, and whether a check fails on it. */
export type BranchPr = { number: number; failing: boolean };

const glance = ({ pr, state }: PrChecks): BranchPr | undefined =>
  pr && (pr.state === 'open' || pr.state === 'draft')
    ? { number: pr.number, failing: state === 'failing' }
    : undefined;

/**
 * `branch`'s open pull request, looked at now and then while the Checks panel is not `shown`. A
 * project it cannot be read for (no origin, no sign-in) is asked once: the panel says why.
 */
export function useBranchPr(project?: string, branch?: string, shown?: boolean) {
  const look = useLook();
  const [found, setFound] = useState<{ key: string; pr?: BranchPr }>();
  const key = `${project} ${branch}`;
  useEffect(() => {
    if (!project || !branch || shown) return;
    let over = false;
    const read = async () => {
      const result = await look('prs.checks', { project, branch });
      if (over) return;
      if (result.ok) setFound({ key, pr: glance(result.data) });
      else {
        setFound((last) => (last?.key === key ? last : { key }));
        if (!PASSING.includes(result.error.code)) window.clearInterval(timer);
      }
    };
    const timer = window.setInterval(() => void read(), EVERY_MS);
    void read();
    return () => {
      over = true;
      window.clearInterval(timer);
    };
  }, [look, project, branch, shown, key]);
  return {
    pr: found?.key === key ? found.pr : undefined,
    pending: Boolean(project && branch && !shown && found?.key !== key),
  };
}
