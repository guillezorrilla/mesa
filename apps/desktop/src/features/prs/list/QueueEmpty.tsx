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
  mine: {
    title: 'You have no open pull requests',
    message: 'Yours show up here, also the ones agents open in your name.',
  },
  everyone: {
    title: 'No one else has a pull request here',
    message: 'The ones others open show up here.',
  },
};
/** The title of a tab that would be wrong about the ones that did not read. */
const NOTHING_READ: Partial<Record<QueueTab, string>> = {
  all: 'Nothing to review in what could be read',
  mine: 'None of yours in what could be read',
  everyone: 'No one else has one in what could be read',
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
  const nothingRead = props.missing && NOTHING_READ[props.tab];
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
      ) : nothingRead ? (
        <CenteredState icon={CircleCheck} title={nothingRead} message="Below is what could not." />
      ) : (
        <CenteredState icon={CircleCheck} {...NOTHING[props.tab]} />
      )}
    </div>
  );
}
