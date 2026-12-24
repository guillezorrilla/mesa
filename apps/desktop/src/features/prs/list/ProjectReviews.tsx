import type { PrRow, PrSetupRow } from '@mesa/core';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import type { PrRef } from '@/lib/client/projects/prs';
import { useKept } from '@/lib/keptValue';
import { useNow } from '@/lib/time/useNow';
import { PutOnGitHub } from '../setup/PutOnGitHub';
import { usePrs } from '../usePrs';
import { CheckedLine } from './CheckedLine';
import { ReviewsList } from './ReviewsList';

/**
 * The Reviews list narrowed to one project: its open PRs grouped by status, read when it opens; All
 * open PRs adds the ones not for me, and stays as last set across visits and restarts.
 */
export function ProjectReviews(props: {
  project: string;
  onSetup: (row: PrSetupRow) => void;
  onOpen: (pr: PrRow) => void;
  current?: PrRef;
  /** `project#number` of the PRs a live review session works on. */
  reviewing?: ReadonlySet<string>;
}) {
  const [kept, keep] = useKept('mesa.reviews.all');
  const all = kept === 'yes';
  const prs = usePrs({ project: props.project, ...(all ? { all: true } : {}) });
  const now = useNow();
  return (
    <div data-testid="project-reviews" className="flex h-full flex-col gap-3">
      <PutOnGitHub project={props.project} shape="line" />
      <div className="flex items-center gap-3 px-1">
        <Switch
          id="reviews-all"
          checked={all}
          onCheckedChange={(on) => keep(on ? 'yes' : undefined)}
        />
        <Label htmlFor="reviews-all">All open PRs</Label>
      </div>
      <div className="min-h-0 flex-1">
        <ReviewsList
          read={prs.list}
          by="status"
          onSetup={props.onSetup}
          onOpen={props.onOpen}
          current={props.current}
          reviewing={props.reviewing}
          now={now}
        />
      </div>
      <CheckedLine prs={prs} now={now} className="border-t px-1 pt-2" />
    </div>
  );
}
