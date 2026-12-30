import type { ApiAutomationAction, ApiMonitorSettings } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useToast } from '@/components/status/Toast';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';

export function useAutomation() {
  const read = useCommand('api.automation', { action: 'inspect' });
  const call = useCall();
  const toast = useToast();
  const [pending, start] = useTransition();
  const [error, setError] = useState('');
  const [draft, edit] = useState<{
    seconds: string;
    retries: number;
    example: string;
    route: ApiMonitorSettings['route'];
  }>();
  const monitor = read.data?.monitor;
  const values =
    draft ??
    (monitor && {
      seconds: String(monitor.seconds),
      retries: monitor.retries,
      example: JSON.stringify(monitor.example, null, 2),
      route: monitor.route,
    });

  function send(input: ApiAutomationAction) {
    if (pending) return;
    start(async () => {
      const result = await call('api.automation', input);
      if (!result.ok) {
        setError(result.error.message);
        return;
      }
      const next = result.data;
      read.mutate(() => next);
      if (input.action !== 'tick' || !draft) setError('');
      if (input.action === 'configure') edit(undefined);
      const latest = next.monitor.history[0];
      const notice =
        next.notification ?? (latest?.at !== monitor?.history[0]?.at ? latest?.notification : null);
      if (notice && next.monitor.nextAt !== null)
        toast(`Local monitor ${notice}.`, notice === 'failed' ? 'alert' : 'confirmation');
    });
  }
  useEvery(
    () => {
      if (monitor && monitor.nextAt !== null && Date.now() >= monitor.nextAt)
        send({ action: 'tick' });
    },
    !monitor || monitor.nextAt === null ? undefined : error ? 30000 : 1000,
  );

  function save() {
    if (!values) return;
    let example: ApiMonitorSettings['example'];
    try {
      const { ok, failFirst = 0 } = JSON.parse(values.example);
      if (typeof ok !== 'boolean' || !Number.isInteger(failFirst)) throw Error();
      example = { ok, failFirst };
    } catch {
      setError('Use a JSON object with boolean ok and optional integer failFirst.');
      return;
    }
    send({ action: 'configure', ...values, seconds: Number(values.seconds), example });
  }
  return {
    read,
    monitor,
    values,
    dirty: !!draft,
    edit,
    pending,
    error,
    save,
    send,
    discard: () => {
      edit(undefined);
      setError('');
    },
  };
}
