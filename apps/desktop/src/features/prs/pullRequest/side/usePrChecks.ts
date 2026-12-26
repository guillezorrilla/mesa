import type { PrDetail } from '@mesa/core';
import { useEffect, useEffectEvent, useRef } from 'react';
import { checksOf } from '../../checks/failingChecks';
import { useChecks } from '../../checks/useChecks';

/**
 * The pull request's checks as they are now, read again when its head moves; `onChanged` once they are
 * no longer as `pr` has them. Until they are read they are `pr`'s, which do not name their logs.
 */
export function usePrChecks(pr: PrDetail, onChanged: () => void) {
  const { data, error, busy, refresh } = useChecks(pr.project, { number: pr.number });
  const known = checksOf(pr);
  const list = data?.checks ?? pr.checkList;
  const stand = data ? checksOf({ checks: data.state, checkList: list }) : known;
  const { state, failing } = stand;
  const compare = useEffectEvent(() => {
    if (state !== known.state || failing !== known.failing) onChanged();
  });
  // Once for each change, as the two reads may never agree on a very long list.
  // biome-ignore lint/correctness/useExhaustiveDependencies: these are the change.
  useEffect(() => compare(), [state, failing]);
  const head = useRef(pr.headSha);
  useEffect(() => {
    if (head.current === pr.headSha) return;
    head.current = pr.headSha;
    void refresh();
  }, [pr.headSha, refresh]);
  return { list, stand, error: data ? undefined : error, busy, refresh: () => void refresh() };
}
