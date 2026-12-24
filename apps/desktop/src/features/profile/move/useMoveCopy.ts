import type { ProjectMove } from '@mesa/core';
import { useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import type { Copied } from './CopiedStep';
import type { useMoveDraft } from './useMoveDraft';
import type { useMovePlan } from './useMovePlan';

/**
 * Copying what `draft` picked, as its `plan` showed it, out of profile `current`; and going on with
 * a move already begun, which is `copied` again or fills the draft. `forget` drops why a copy failed.
 */
export function useMoveCopy(
  draft: ReturnType<typeof useMoveDraft>,
  { plan, ready, again }: Pick<ReturnType<typeof useMovePlan>, 'plan' | 'ready' | 'again'>,
  current: string | undefined,
) {
  const moves = useCommand('moves.list');
  const [copied, setCopied] = useState<Copied>();
  const [failed, setFailed] = useState<string>();
  const { acting, act } = useAct();
  const call = useCall();
  // A vault that any move copied whole is never touched again.
  const kept = moves.data?.some((move) => move.wholeVault && move.state !== 'undone') ?? false;

  const copy = () =>
    act(async () => {
      if (!draft.choice || !plan || !ready) return undefined;
      setFailed(undefined);
      // The place that was shown, also when it was Mesa's suggestion.
      const vault = plan.to.vaultFor ? plan.to.vault : undefined;
      const result = await call('moves.copy', { ...draft.choice, vault });
      if (!result.ok || !result.data.move) {
        setFailed(result.ok ? 'Nothing was copied.' : result.error.message);
        again();
        void moves.refresh();
        return undefined;
      }
      const { move, from, to, wholeVault, projects: names } = result.data;
      setCopied({ id: move, from, to: to.profile, whole: wholeVault || kept, projects: names });
      return undefined;
    });
  const open = (move: ProjectMove) => {
    if (move.state === 'copied' || move.left)
      setCopied({
        id: move.id,
        from: current ?? 'this profile',
        to: move.to,
        whole: kept,
        projects: move.projects,
        left: move.left?.how,
      });
    else {
      draft.setExisting(move.to);
      draft.setProjects(move.projects);
      draft.setWhole(move.wholeVault);
      draft.setTake(move.take);
    }
  };

  const forget = () => setFailed(undefined);
  return { moves, copied, failed, acting, copy, open, forget };
}
