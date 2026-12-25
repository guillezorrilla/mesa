import type { PrDetail } from '@mesa/core';
import { RetryAlert } from '@/components/status/RetryAlert';
import { CheckList } from '../../checks/CheckList';
import { ChecksBar } from '../../checks/ChecksBar';
import { ChecksFact } from '../../checks/ChecksFact';
import { usePrChecks } from './usePrChecks';

/** The pull request's checks: what fails first, with its log, and read again by itself. */
export function ChecksPanel(props: {
  pr: PrDetail;
  /** They are not as `pr` has them any more. */
  onChanged: () => void;
}) {
  const { pr } = props;
  const { list, stand, error, busy, refresh } = usePrChecks(pr, props.onChanged);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-1 pt-2">
      <div className="pr-1.5 pl-3">
        <ChecksBar provider={pr.provider} busy={busy} onRefresh={refresh}>
          <ChecksFact named checks={stand} className="shrink-0 font-medium text-[13px]" />
        </ChecksBar>
      </div>
      {error && (
        <RetryAlert
          className="mx-3 mb-2 w-auto"
          title="The checks could not be read"
          message={error.message}
          onRetry={refresh}
        />
      )}
      <CheckList read={{ project: pr.project, provider: pr.provider, checks: list }} showsLog />
    </div>
  );
}
