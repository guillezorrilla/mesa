import { useEffect, useEffectEvent, useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useCommandWhen } from '@/lib/calls/useCommand';
import { hooksReady } from './hookAgents';
import { useUpdateHooks } from './useUpdateHooks';

/** Read again on open: an inbox notice can outlive the problem it describes. */
export function useHooksUpdateDialog(onRecheck?: () => Promise<void>) {
  const hooks = useCommandWhen(false, 'hooks.status');
  const [opening, setOpening] = useState(true);
  const { refreshEverywhere } = hooks;
  useEffect(() => {
    void refreshEverywhere().then(() => setOpening(false));
  }, [refreshEverywhere]);
  const doctor = useCommandWhen(false, 'doctor.run');
  const update = useUpdateHooks();
  const { acting, act } = useAct();
  const [failure, setFailure] = useState<string>();
  const [installed, setInstalled] = useState<{ review?: string; warning?: string }>();
  const busy = opening || acting || hooks.busy;
  const current = hooksReady(hooks.data);
  const finished =
    !busy && !hooks.error && !!hooks.data && !hooks.data.needsUpdate && (!installed || current);
  const recheck = () => {
    doctor.forget();
    return onRecheck ? onRecheck() : doctor.refreshEverywhere();
  };
  // A CLI update can have fixed the problem while the notice was visible.
  const reconcile = useEffectEvent(recheck);
  useEffect(() => {
    if (finished && !installed) void reconcile();
  }, [finished, installed]);
  const submit = () =>
    act(async () => {
      if (busy || finished) return;
      setFailure(undefined);
      // A failed read retries the check alone, never the write.
      if (!hooks.error && hooks.data) {
        const changed = await update(setFailure);
        if (!changed) return;
        setInstalled({
          review: changed.codexReview ?? installed?.review,
          warning: changed.result.warning,
        });
      }
      // A read started before the write cannot verify it.
      hooks.forget();
      if (hooks.error && !installed) await refreshEverywhere();
      else await Promise.all([refreshEverywhere(), recheck()]);
    });
  return {
    status: hooks.data,
    busy,
    finished,
    current,
    submit,
    updating: acting && !hooks.busy && !hooks.error,
    ...installed,
    error:
      hooks.error?.message ??
      failure ??
      (installed && !busy && !current
        ? 'Some hooks are still out of date or missing. Check the agent settings and try again.'
        : undefined),
  };
}
