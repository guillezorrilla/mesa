import type { HandedWork, Result } from '@mesa/core';
import { useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';

/** What a picked bot would get with the session `task` names, and what stops for it; nothing without one. */
export function useHandedWork(task: string | undefined) {
  const call = useCall();
  const [work, setWork] = useState<HandedWork>();
  const [refused, setRefused] = useState<string>();
  /** The last look asked for: one before it may answer later. */
  const asked = useRef(0);
  return {
    work,
    refused,
    /** The sessions the person is asked to stop for it. */
    asks: (work?.stops ?? []).filter((stop) => stop.asks).map((stop) => stop.session),
    look: async (name: string) => {
      if (!task) return;
      const id = ++asked.current;
      setWork(undefined);
      setRefused(undefined);
      const reply = await call('bots.sendPreview', { name, task });
      if (id !== asked.current) return;
      if (reply.ok) setWork(reply.data);
      else setRefused(reply.error.message);
    },
    /** The reply of a send: one refused as a session works by now shows that, for another yes. */
    checked: <T>(reply: Result<T>): Result<T> => {
      const now = !reply.ok && (reply.error.details as { work?: HandedWork } | undefined)?.work;
      if (!now) return reply;
      setWork(now);
      const message = 'It started to work meanwhile. Send it again to stop it.';
      return { ok: false, error: { ...reply.error, message } };
    },
  };
}
