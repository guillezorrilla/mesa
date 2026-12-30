import type { ApiProposal, ApiRequest } from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Conversation, Turn } from './threads';

/** What `answer` proposes for the draft `request`, read again when either changes. */
export function useProposal(
  { project, checkout, general }: Pick<Conversation, 'project' | 'checkout'> & { general: boolean },
  turn: Turn,
  answer?: string,
  request?: ApiRequest,
) {
  const call = useCall();
  const [read, setRead] = useState<{ key: string; data?: ApiProposal; error?: string }>();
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
    void call('api.proposal', JSON.parse(key)).then((result) => {
      if (current)
        setRead(result.ok ? { key, data: result.data } : { key, error: result.error.message });
    });
    return () => {
      current = false;
    };
  }, [call, key]);
  return key && read?.key === key ? read : undefined;
}
