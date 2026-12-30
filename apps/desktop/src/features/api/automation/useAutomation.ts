import type { ApiAutomation, ApiAutomationAction } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';
import { type AutomationDraft, draftOf, settingsOf } from './draft';

// Capture and diagnosis may wait longer than a monitor interval. Keep their controls independent.
function useOperation() {
  const call = useCall();
  const { acting, act } = useAct();
  const active = useRef<string | undefined>(undefined);
  const queued = useRef<() => Promise<void>>(undefined);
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

  async function run(input: ApiAutomationAction, apply: (data: ApiAutomation) => void) {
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
  }

  function send(input: ApiAutomationAction, apply: (data: ApiAutomation) => void) {
    void act(async () => {
      await run(input, apply);
      const next = queued.current;
      queued.current = undefined;
      await next?.();
      return undefined;
    });
  }

  /** Cancels what runs and sends this once it has ended, so its answer is the last one to show. */
  function interrupt(input: ApiAutomationAction, apply: (data: ApiAutomation) => void) {
    if (!active.current) return send(input, apply);
    queued.current = () => run(input, apply);
    void cancel();
  }
  return { pending: acting, send, interrupt, task, cancel, stopping, error };
}

export function useAutomation() {
  const read = useCommand('api.automation', { action: 'inspect' });
  const toast = useToast();
  const check = useOperation();
  const manual = useOperation();
  const [validation, setError] = useState('');
  const [draft, edit] = useState<AutomationDraft>();
  const monitor = read.data?.monitor;
  const values = draft ?? (monitor && draftOf(monitor));

  const error = validation || check.error || manual.error;

  function send(input: ApiAutomationAction) {
    if (['capture', 'replay', 'clear', 'diagnose'].includes(input.action)) {
      manual.send(input, (next) => {
        // The answer is kept on its run. Take only that, as a check may have finished since.
        const { diagnosis } = next;
        if (diagnosis?.output === 'cancelled' || diagnosis?.output === 'unavailable') {
          toast(`Diagnosis ${diagnosis.output}.`, 'alert');
          return;
        }
        if (diagnosis?.retained === false) {
          toast(`Diagnosis: ${diagnosis.output}. The run is no longer in history.`, 'alert');
          read.refresh();
          return;
        }
        read.mutate((current) =>
          diagnosis
            ? {
                ...current,
                monitor: {
                  ...current.monitor,
                  history: current.monitor.history.map((run) =>
                    run.id === diagnosis.id ? { ...run, diagnosis } : run,
                  ),
                },
              }
            : {
                ...current,
                webhook: next.webhook,
                capture: next.capture,
                replay: next.replay,
              },
        );
      });
      return;
    }
    const start = input.action === 'pause' ? check.interrupt : check.send;
    start(input, (next) => {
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

  const until = read.data?.webhook?.state === 'captured' ? read.data.webhook.until : null;
  useEvery(
    () => {
      if (until && Date.now() >= until) read.refresh();
    },
    until ? 1000 : undefined,
  );

  function save() {
    if (!values) return;
    const settings = settingsOf(values);
    if (typeof settings === 'string') setError(settings);
    else send({ action: 'configure', ...settings });
  }
  return {
    read,
    monitor,
    values,
    dirty: !!draft,
    edit,
    check,
    manual,
    error,
    save,
    send,
    discard: () => {
      edit(undefined);
      setError('');
    },
  };
}
