import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { useKept } from '@/lib/keptValue';
import { PutOnGitHub } from '../setup/PutOnGitHub';
import { usePrs } from '../usePrs';
import { type QueueProps, ReviewsQueue } from './ReviewsQueue';

/**
 * The queue of one project, read when it opens; All open PRs adds the ones not for me, and stays as
 * last set across visits and restarts.
 */
export function ProjectQueue({ project, ...queue }: QueueProps & { project: string }) {
  const [kept, keep] = useKept('mesa.reviews.all');
  const all = kept === 'yes';
  const prs = usePrs({ project, ...(all ? { all: true } : {}) });
  return (
    <ReviewsQueue prs={prs} {...queue}>
      <div data-testid="project-reviews" className="grid gap-2 pb-1">
        <PutOnGitHub project={project} shape="line" />
        <div className="flex items-center gap-3 px-1">
          <Switch
            id="reviews-all"
            checked={all}
            onCheckedChange={(on) => keep(on ? 'yes' : undefined)}
          />
          <Label htmlFor="reviews-all">All open PRs</Label>
        </div>
      </div>
    </ReviewsQueue>
  );
}
