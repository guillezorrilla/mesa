import { CircleCheck, SearchX, Unplug } from 'lucide-react';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import type { QueueTab } from './queueGroups';

const NOTHING: Record<QueueTab, { title: string; message: string }> = {
  all: { title: 'Nothing to review', message: 'New review requests show up here.' },
  you: { title: 'Nothing is your turn', message: 'What waits for you shows up here.' },
  waiting: {
    title: 'You are not waiting on anyone',
    message: 'Pull requests you answered show up here.',
  },
  done: {
    title: 'Nothing done this week',
    message: 'What you reviewed shows up here for 7 days once it is merged or closed.',
  },
};

/**
 * A tab with no rows, a little above the middle: none read, none there, or none that match the filter,
 * with the way to clear it.
 */
export function QueueEmpty(props: {
  tab: QueueTab;
  /** No project gave an answer, so nothing is known to be empty. */
  unread: boolean;
  /** Some pull requests did not read, so one of those may need me. */
  missing: boolean;
  query: string;
  onClear: () => void;
}) {
  const query = props.query.trim();
  return (
    <div data-testid="queue-empty" className="h-4/5 min-h-64">
      {props.unread ? (
        <CenteredState
          icon={Unplug}
          title="No project could be read"
          message="Below is what each one needs."
        />
      ) : query ? (
        <CenteredState
          icon={SearchX}
          title={`No pull request here matches "${query}"`}
          message="Try a title, a person or a number."
          action={
            <Button size="sm" variant="outline" onClick={props.onClear}>
              Clear the filter
            </Button>
          }
        />
      ) : props.missing && props.tab === 'all' ? (
        <CenteredState
          icon={CircleCheck}
          title="Nothing to review in what could be read"
          message="Below is what could not."
        />
      ) : (
        <CenteredState icon={CircleCheck} {...NOTHING[props.tab]} />
      )}
    </div>
  );
}
