import { said } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

/** Pushes a checkout's branch to its upstream, and says so. */
export function usePush(target: { project: string; checkout?: string }, onPushed: () => void) {
  const run = useRun();
  const { acting, act } = useAct();
  const push = () =>
    act(async () => {
      const result = await run('git.push', target);
      if (!result) return undefined;
      onPushed();
      return said(`Pushed ${result.remote}/${result.upstream}`, result);
    });
  return { acting, push };
}
