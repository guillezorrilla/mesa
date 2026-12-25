import type { PrChecks } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { RefreshCw } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { PrStateBadge } from '../PrStateBadge';
import { PageLink } from './PageLink';

type Pr = NonNullable<PrChecks['pr']>;

/** What runs each provider's checks. */
const RUNS_ON: Record<PrChecks['provider'], string> = {
  github: 'GitHub Actions',
  bitbucket: 'Bitbucket Pipelines',
};

/** The pull request's number, state and title, its page, and Refresh. */
export function ChecksHead(props: {
  pr: Pr;
  provider: PrChecks['provider'];
  busy: boolean;
  onRefresh: () => void;
}) {
  const { pr } = props;
  return (
    <header className="grid gap-1 px-3 pt-3 pb-2">
      <div className="flex min-w-0 items-center gap-2">
        <span className="font-semibold text-sm tabular-nums">#{pr.number}</span>
        <PrStateBadge state={pr.state} />
        <span className="min-w-0 truncate text-muted-foreground text-xs">
          {RUNS_ON[props.provider]}
        </span>
        <span className="ml-auto flex shrink-0 items-center">
          <IconButton
            label="Refresh"
            icon={RefreshCw}
            disabled={props.busy}
            onClick={props.onRefresh}
          />
          <PageLink href={pr.url} label={`Open #${pr.number} on ${PR_CLIS[props.provider].name}`} />
        </span>
      </div>
      <h3 className="break-words font-medium text-sm leading-snug">{pr.title}</h3>
    </header>
  );
}
