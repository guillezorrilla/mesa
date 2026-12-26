import type { StashEntry } from '@mesa/core';
import { useState } from 'react';
import { said, warningOf } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';

/** A checkout's stashes: the new one's message, and stashing, applying, popping and dropping. */
export function useStashes(target: { project: string; checkout?: string }, onChanged: () => void) {
  const [message, setMessage] = useState('');
  const [dropping, setDropping] = useState<StashEntry>();
  const stashes = useCommand('git.stashes', target);
  const run = useRun();
  const { acting, act } = useAct();
  const changed = async () => {
    await stashes.refresh();
    onChanged();
  };
  const create = () =>
    act(async () => {
      const result = await run('git.stashCreate', {
        ...target,
        message: message || undefined,
      });
      if (!result) return undefined;
      setMessage('');
      await changed();
      return result.created ? warningOf(result) : said('No changes to stash', result);
    });
  // The listed oid goes along: a stash pushed meanwhile shifts every ref, and core refuses then.
  const change = (action: 'Apply' | 'Pop' | 'Drop', { ref, oid }: StashEntry) =>
    act(async () => {
      const result = await run(`git.stash${action}`, {
        ...target,
        ref,
        oid,
      });
      if (!result) return undefined;
      setDropping(undefined);
      await changed();
      return warningOf(result);
    });
  return {
    stashes,
    message,
    setMessage,
    /** The stash whose drop asks to be confirmed. */
    dropping,
    setDropping,
    acting,
    create,
    change,
  };
}
