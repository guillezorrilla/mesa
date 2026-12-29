import type { SharePreview } from '@mesa/core';
import { useState } from 'react';
import type { Company } from '@/features/organization/company';
import { type CommandError, useCall, useCommand } from '@/lib/calls/useCommand';
import type { ShareChoice } from '@/lib/client/sessions/share';
import { hasCompanyKey, reasonOf } from './shareWords';
import { useSharePreview } from './useSharePreview';

/**
 * A share being set up: what is picked of session `session`, what that would send, why it cannot be
 * shared, and `share`, which makes it.
 */
export function useNewShare(
  session: string,
  company: Company | undefined,
  onShared: () => Promise<void>,
) {
  const call = useCall();
  const store = useCommand('share.store');
  const [picked, setPicked] = useState<Omit<ShareChoice, 'session'> & { days: number }>({
    diff: true,
    days: 7,
  });
  // Not in the state: the dialog can stay open while another session is chosen.
  const choice = { ...picked, session };
  const [sharing, setSharing] = useState(false);
  const [refused, setRefused] = useState<CommandError>();
  const { preview, error, counting, refresh } = useSharePreview(choice);
  // What the diff has while it is in, still told once it is switched off.
  const [withDiff, setWithDiff] = useState<SharePreview>();
  if (preview && choice.diff && preview !== withDiff) setWithDiff(preview);
  const known = preview ?? withDiff;
  const tooLarge = error?.details as { allTurns?: number; maxTurns?: number } | undefined;
  const turns = known?.maxTurns ?? known?.allTurns ?? tooLarge?.maxTurns ?? tooLarge?.allTurns;
  // A project can keep its shares to the person's own bucket, whatever was picked.
  const own = preview?.own ?? (choice.store ?? store.data?.store) === 'own';
  const hasOwn = Boolean(store.data?.bucket && store.data.key);
  const audience =
    choice.audience ?? preview?.audience ?? (hasCompanyKey(company) ? 'company' : 'link');
  const failed = error ?? refused;
  const tooBig = !counting && reasonOf(failed) === 'too_large' ? failed : undefined;
  // One of the last choice is not told while the new one is checked.
  const problem = tooBig || (counting && !refused) ? undefined : failed;
  const share = async () => {
    setSharing(true);
    setRefused(undefined);
    const made = await call('share.create', { ...choice, expect: preview?.expect });
    if (made.ok) await onShared();
    else {
      setRefused(made.error);
      if (reasonOf(made.error) === 'crew_changed' || reasonOf(made.error) === 'not_agreed')
        refresh();
    }
    setSharing(false);
  };
  /** Another choice: what refused the last one no longer stands. */
  const pick = (change: Partial<typeof picked>) => {
    setRefused(undefined);
    setPicked((now) => ({ ...now, ...change }));
  };
  return {
    choice,
    pick,
    store,
    own,
    hasOwn,
    audience,
    preview,
    known,
    withDiff,
    turns,
    counting,
    tooBig,
    problem,
    sharing,
    share,
  };
}
