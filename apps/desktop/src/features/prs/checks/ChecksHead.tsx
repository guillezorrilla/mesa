import type { PrChecks } from '@mesa/core';
import { ExternalLink as ExternalIcon, GitMerge, GitPullRequest, RefreshCw } from 'lucide-react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { IconButton } from '@/components/controls/IconButton';
import { Badge } from '@/components/ui/badge';
import { cn } from '@/lib/utils';
import { FORGE } from './forge';

type Pr = NonNullable<PrChecks['pr']>;

const STATE: Record<Pr['state'], { label: string; tone: string }> = {
  open: { label: 'Open', tone: 'bg-state-idle/15 text-state-idle' },
  draft: { label: 'Draft', tone: 'bg-muted text-muted-foreground' },
  merged: { label: 'Merged', tone: 'bg-state-working/15 text-state-working' },
  closed: { label: 'Closed', tone: 'bg-state-failed/15 text-state-failed' },
};

/** The pull request's number, state and title, its page, and Refresh. */
export function ChecksHead(props: {
  pr: Pr;
  provider: PrChecks['provider'];
  busy: boolean;
  onRefresh: () => void;
}) {
  const { pr } = props;
  const state = STATE[pr.state];
  const forge = FORGE[props.provider];
  const Icon = pr.state === 'merged' ? GitMerge : GitPullRequest;
  return (
    <header className="grid gap-1 px-3 pt-3 pb-2">
      <div className="flex min-w-0 items-center gap-2">
        <span className="font-semibold text-sm tabular-nums">#{pr.number}</span>
        <Badge className={state.tone}>
          <Icon aria-hidden />
          {state.label}
        </Badge>
        <span className="min-w-0 truncate text-muted-foreground text-xs">{forge.checks}</span>
        <span className="ml-auto flex shrink-0 items-center">
          <IconButton
            label="Refresh"
            icon={RefreshCw}
            disabled={props.busy}
            onClick={props.onRefresh}
          />
          <ExternalLink href={pr.url} className={LINK_ICON}>
            <ExternalIcon aria-label={`Open #${pr.number} on ${forge.name}`} className="size-4" />
          </ExternalLink>
        </span>
      </div>
      <h3 className={cn('break-words font-medium text-sm leading-snug')}>{pr.title}</h3>
    </header>
  );
}

/** A link drawn as an icon button. */
export const LINK_ICON =
  'grid size-8 shrink-0 place-items-center rounded-md text-muted-foreground outline-none hover:bg-accent hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50';
