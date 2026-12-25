import type { PrDetail } from '@mesa/core';
import { useEffect, useEffectEvent } from 'react';
import { RetryAlert } from '@/components/status/RetryAlert';
import { CheckList } from '../../checks/CheckList';
import { ChecksBar } from '../../checks/ChecksBar';
import { ChecksFact } from '../../checks/ChecksFact';
import { failingChecks } from '../../checks/failingChecks';
import { useChecks } from '../../checks/useChecks';

/** The pull request's checks as they are now: what fails first, with its log, and read again by itself. */
export function ChecksPanel(props: {
  pr: PrDetail;
  /** They are not as `pr` has them any more. */
  onChanged: () => void;
}) {
  const { pr } = props;
  const { data, error, busy, refresh } = useChecks(pr.project, { number: pr.number });
  // Until they are read, those the pull request came with, which do not name their logs.
  const checks = data?.checks ?? pr.checkList;
  const state = data ? data.state : pr.checks;
  const failing = failingChecks({ checkList: checks });
  const compare = useEffectEvent(() => {
    if (data && (state !== pr.checks || failing !== failingChecks(pr))) props.onChanged();
  });
  // Once for each change, as the two reads may never agree on a very long list.
  // biome-ignore lint/correctness/useExhaustiveDependencies: these are the change.
  useEffect(() => compare(), [state, failing]);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-1 pt-2">
      <div className="pr-1.5 pl-3">
        <ChecksBar provider={pr.provider} busy={busy} onRefresh={() => void refresh()}>
          <ChecksFact
            named
            checks={{ state: state ?? 'none', failing }}
            className="shrink-0 font-medium text-[13px]"
          />
        </ChecksBar>
      </div>
      {!data && error && (
        <RetryAlert
          className="mx-3 mb-2 w-auto"
          title="The checks could not be read"
          message={error.message}
          onRetry={() => void refresh()}
        />
      )}
      <CheckList read={{ project: pr.project, provider: pr.provider, checks }} showsLog />
    </div>
  );
}
