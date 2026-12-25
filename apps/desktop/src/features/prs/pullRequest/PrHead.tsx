import type { PrDetail } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { ArrowLeft } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Stat } from '@/components/figures/Stat';
import { ChecksFact } from '../checks/ChecksFact';
import { failingChecks } from '../checks/failingChecks';
import { PageLink } from '../checks/PageLink';
import { HeadBadges } from './HeadBadges';

/** The pull request's title and what it is, the way back to the list, and what can be done with it. */
export function PrHead(props: {
  pr: PrDetail;
  onBack: () => void;
  /** Shows its checks. */
  onChecks: () => void;
  /** Its actions. */
  children: ReactNode;
}) {
  const { pr } = props;
  const failing = failingChecks(pr);
  return (
    // In a narrow window the actions go under the title.
    <header className="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-2">
      <IconButton
        label="Back to Reviews"
        icon={ArrowLeft}
        data-testid="back-to-reviews"
        onClick={props.onBack}
      />
      <div className="mr-2 min-w-72 flex-1 basis-0">
        <h1 className="flex min-w-0 items-center gap-2 text-[15px]">
          <span title={pr.title} className="min-w-0 truncate font-semibold">
            {pr.title}
          </span>
          <span className="shrink-0 text-muted-foreground tabular-nums">#{pr.number}</span>
          <HeadBadges pr={pr} />
        </h1>
        <div className="mt-0.5 flex min-w-0 items-center gap-3 text-muted-foreground text-xs">
          <span className="shrink-0 text-foreground">{pr.author}</span>
          <span title={`${pr.branch} -> ${pr.base}`} className="min-w-0 truncate font-mono">
            {pr.branch} {'->'} {pr.base}
          </span>
          <Stat added={pr.additions} removed={pr.deletions} />
          <ChecksFact
            named
            checks={{ state: pr.checks ?? 'none', failing }}
            className="shrink-0"
            onOpen={props.onChecks}
          />
        </div>
      </div>
      <div className="ml-auto flex shrink-0 items-center gap-2">
        {props.children}
        <PageLink href={pr.url} label={`Open on ${PR_CLIS[pr.provider].name}`} />
      </div>
    </header>
  );
}
