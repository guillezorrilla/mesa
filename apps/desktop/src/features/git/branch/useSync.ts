import { said } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

/** Pushes a checkout's branch to its upstream or pulls it from there, and says so. */
export function useSync(target: { project: string; checkout?: string }, onDone: () => void) {
  const run = useRun();
  const { acting, act } = useAct();
  const sync = (action: 'push' | 'pull') =>
    act(async () => {
      const result = await run(action === 'push' ? 'git.push' : 'git.pull', target);
      if (!result) return undefined;
      onDone();
      return said(
        `${action === 'push' ? 'Pushed' : 'Pulled'} ${result.remote}/${result.upstream}`,
        result,
      );
    });
  return { acting, sync };
}
