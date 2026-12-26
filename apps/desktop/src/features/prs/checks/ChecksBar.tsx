import type { PrChecks } from '@mesa/core';
import { RefreshCw } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';

/** What runs each provider's checks. */
const RUNS_ON: Record<PrChecks['provider'], string> = {
  github: 'GitHub Actions',
  bitbucket: 'Bitbucket Pipelines',
};

/** The line over a pull request's checks: what they are of or how they stand, what runs them, and Refresh. */
export function ChecksBar(props: {
  provider: PrChecks['provider'];
  busy: boolean;
  onRefresh: () => void;
  /** After Refresh. */
  end?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="flex min-w-0 items-center gap-2">
      {props.children}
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
        {props.end}
      </span>
    </div>
  );
}
