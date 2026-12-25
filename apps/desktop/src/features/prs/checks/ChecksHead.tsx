import type { PrChecks } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { PrStateBadge } from '../PrStateBadge';
import { ChecksBar } from './ChecksBar';
import { PageLink } from './PageLink';

/** The pull request's number, state and title, its page, and Refresh. */
export function ChecksHead(props: {
  pr: NonNullable<PrChecks['pr']>;
  provider: PrChecks['provider'];
  busy: boolean;
  onRefresh: () => void;
}) {
  const { pr } = props;
  return (
    <header className="grid gap-1 px-3 pt-3 pb-2">
      <ChecksBar
        provider={props.provider}
        busy={props.busy}
        onRefresh={props.onRefresh}
        end={
          <PageLink href={pr.url} label={`Open #${pr.number} on ${PR_CLIS[props.provider].name}`} />
        }
      >
        <span className="font-semibold text-sm tabular-nums">#{pr.number}</span>
        <PrStateBadge state={pr.state} />
      </ChecksBar>
      <h3 className="break-words font-medium text-sm leading-snug">{pr.title}</h3>
    </header>
  );
}
