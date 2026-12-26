import type { PrRow } from '@mesa/core';
import { ArrowLeft } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Stat } from '@/components/figures/Stat';
import { CenteredState } from '@/components/status/CenteredState';
import { useSharedPrs } from '../usePrs';

/** A pull request opened for the first time: what the Reviews list knows of it, while it is read. */
export function PrOpening(props: { project: string; number: number; onBack: () => void }) {
  const is = (pr: PrRow) => pr.project === props.project && pr.number === props.number;
  const row = useSharedPrs()?.list.data?.prs.find(is);
  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="flex shrink-0 items-center gap-2 border-b px-3 py-2">
        <IconButton
          label="Back to Reviews"
          icon={ArrowLeft}
          data-testid="back-to-reviews"
          onClick={props.onBack}
        />
        {row && (
          <div className="min-w-0 flex-1">
            <h1 className="flex min-w-0 items-center gap-2 text-[15px]">
              <span className="min-w-0 truncate font-semibold">{row.title}</span>
              <span className="shrink-0 text-muted-foreground tabular-nums">#{row.number}</span>
            </h1>
            <div className="mt-0.5 flex min-w-0 items-center gap-3 text-muted-foreground text-xs">
              <span className="shrink-0 text-foreground">{row.author}</span>
              <span className="min-w-0 truncate font-mono">{row.branch}</span>
              <Stat added={row.additions} removed={row.deletions} />
            </div>
          </div>
        )}
      </header>
      <CenteredState message="Reading the pull request..." />
    </div>
  );
}
