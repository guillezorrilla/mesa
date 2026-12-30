import type { ApiLoad } from '@mesa/core/browser';
import { useState } from 'react';

/** Repeats the selection from several users. Rust refuses any host but this Mac. */
export function useLoad() {
  const [on, setOn] = useState(false);
  const [users, setUsers] = useState('5');
  const [seconds, setSeconds] = useState('10');
  const [failed, setFailed] = useState('0');
  const [p95, setP95] = useState('');
  const plan: ApiLoad | undefined = on
    ? {
        users: Number(users),
        durationMs: Math.round(Number(seconds) * 1000),
        maxFailedPercent: Number(failed),
        maxP95Ms: p95.trim() ? Number(p95) : undefined,
      }
    : undefined;
  return {
    on,
    setOn,
    plan,
    fields: [
      { id: 'users', label: 'Users', value: users, set: setUsers, min: 1, max: 20 },
      { id: 'seconds', label: 'Seconds', value: seconds, set: setSeconds, min: 1, max: 60 },
      {
        id: 'failed',
        label: 'Failed at most (%)',
        value: failed,
        set: setFailed,
        min: 0,
        max: 100,
      },
      { id: 'p95', label: 'p95 at most (ms)', value: p95, set: setP95, min: 1, optional: true },
    ],
  };
}

export type LoadSettings = ReturnType<typeof useLoad>;
