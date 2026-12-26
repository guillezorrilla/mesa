import { PutOnGitHub } from '../setup/PutOnGitHub';
import { usePrs } from '../usePrs';
import { type QueueProps, ReviewsQueue } from './ReviewsQueue';

/** The queue of one project, read when it opens; its Everyone tab reads the ones not for me too. */
export function ProjectQueue({ project, ...queue }: QueueProps & { project: string }) {
  const prs = usePrs({ project, ...(queue.look.tab === 'everyone' ? { all: true } : {}) });
  return (
    <ReviewsQueue prs={prs} {...queue} everyone>
      <div data-testid="project-reviews">
        <PutOnGitHub project={project} shape="line" />
      </div>
    </ReviewsQueue>
  );
}
