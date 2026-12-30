import type { ApiAutomation, ApiAutomationAction, ApiMonitorSettings } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';

// Capture and diagnosis may wait longer than a monitor interval. Keep their controls independent.
function useOperation() {
  const call = useCall();
  const { acting, act } = useAct();
  const active = useRef<string | undefined>(undefined);
  const [task, setTask] = useState<ApiAutomationAction['action']>();
  const [stopping, setStopping] = useState(false);
  const [error, setError] = useState('');
  useEffect(
    () => () => {
      if (active.current) void call('api.cancelRun', { runId: active.current });
    },
    [call],
  );

  async function cancel() {
    const runId = active.current;
    if (!runId || stopping) return;
    setStopping(true);
    const result = await call('api.cancelRun', { runId });
    if (active.current === runId && (!result.ok || !result.data.cancelled)) {
      setStopping(false);
      setError(result.ok ? 'Could not find the active run.' : result.error.message);
    }
  }

  function send(input: ApiAutomationAction, apply: (data: ApiAutomation) => void) {
    void act(async () => {
      if ('runId' in input) {
        active.current = input.runId;
        setTask(input.action);
        setStopping(false);
      }
      const result = await call('api.automation', input);
      active.current = undefined;
      setTask(undefined);
      setError(result.ok ? '' : result.error.message);
      if (result.ok) apply(result.data);
      return undefined;
    });
  }
  return { pending: acting, send, task, cancel, stopping, error };
}

export function useAutomation() {
  const read = useCommand('api.automation', { action: 'inspect' });
  const toast = useToast();
  const check = useOperation();
  const manual = useOperation();
  const [diagnosis, setDiagnosis] = useState<ApiAutomation['diagnosis']>();
  const [validation, setError] = useState('');
  const [draft, edit] = useState<{
    seconds: string;
    retries: number;
    example: string;
    route: ApiMonitorSettings['route'];
    flow: ApiMonitorSettings['flow'];
  }>();
  const monitor = read.data?.monitor;
  const values =
    draft ??
    (monitor && {
      seconds: String(monitor.seconds),
      retries: monitor.retries,
      example: JSON.stringify(monitor.example, null, 2),
      route: monitor.route,
      flow: monitor.flow,
    });

  const error = validation || check.error || manual.error;

  function send(input: ApiAutomationAction) {
    if (['capture', 'replay', 'clear', 'diagnose'].includes(input.action)) {
      manual.send(input, (next) => {
        if (input.action === 'diagnose') setDiagnosis(next.diagnosis);
        else
          read.mutate((current) => ({
            ...current,
            webhook: next.webhook,
            capture: next.capture,
            replay: next.replay,
          }));
      });
      return;
    }
    check.send(input, (next) => {
      read.mutate((current) => ({
        ...current,
        monitor: next.monitor,
        installed: next.installed,
        notification: next.notification,
      }));
      if (input.action !== 'tick' || !draft) setError('');
      if (input.action === 'configure') edit(undefined);
      const latest = next.monitor.history[0];
      if (latest && latest.id !== monitor?.history[0]?.id && next.monitor.nextAt !== null) {
        const change = latest.transition ?? latest.notification;
        if (change)
          toast(`Local monitor ${change}.`, change === 'failed' ? 'alert' : 'confirmation');
      }
    });
  }
  useEvery(
    () => {
      if (monitor && monitor.nextAt !== null && Date.now() >= monitor.nextAt)
        send({ action: 'tick', runId: crypto.randomUUID() });
    },
    !monitor || monitor.nextAt === null ? undefined : check.error ? 30000 : 1000,
  );

  useEvery(
    read.refresh,
    (manual.task === 'capture' && !read.data?.webhook) ||
      (manual.task !== 'capture' && read.data?.webhook?.state === 'listening')
      ? 750
      : undefined,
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
    check,
    manual,
    diagnosis,
    error,
    save,
    send,
    discard: () => {
      edit(undefined);
      setError('');
    },
  };
}
