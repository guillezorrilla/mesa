import type { ApiProposal, ApiRequest } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Conversation, Turn } from './threads';

type Read = { key: string; data?: ApiProposal; error?: string };

async function load(call: ReturnType<typeof useCall>, key: string): Promise<Read> {
  const result = await call('api.proposal', JSON.parse(key));
  return result.ok ? { key, data: result.data } : { key, error: result.error.message };
}

/** What `answer` proposes for the draft `request`, read again when either changes. */
export function useProposal(
  { project, checkout, general }: Pick<Conversation, 'project' | 'checkout'> & { general: boolean },
  turn: Turn,
  answer?: string,
  request?: ApiRequest,
) {
  const call = useCall();
  const [read, setRead] = useState<Read>();
  /** The proposal on screen; none once the dialog closes. */
  const shown = useRef<string>(undefined);
  const key =
    answer && turn.kind === 'investigate'
      ? JSON.stringify({
          ...(general ? {} : { project, checkout, revision: turn.revision }),
          reply: answer,
          request,
        })
      : undefined;
  useEffect(() => {
    if (!key) return;
    let current = true;
    shown.current = key;
    void load(call, key).then((next) => {
      if (current) setRead(next);
    });
    return () => {
      current = false;
      shown.current = undefined;
    };
  }, [call, key]);
  if (!key || read?.key !== key) return;
  return {
    ...read,
    /**
     * Read again just before acting on it: false when the code moved meanwhile, which then shows,
     * or when the dialog closed or the draft or answer changed.
     */
    confirm: async () => {
      const next = await load(call, key);
      if (shown.current !== key) return false;
      setRead(next);
      return JSON.stringify(next) === JSON.stringify(read);
    },
  };
}
