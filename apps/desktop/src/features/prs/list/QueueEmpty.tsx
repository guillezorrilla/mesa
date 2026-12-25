import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import type { QueueTab } from './queueGroups';

const NOTHING: Record<QueueTab, string> = {
  all: 'No pull requests need you. One shows here when someone asks for your review.',
  you: 'Nothing is your turn.',
  waiting: 'You are not waiting on anyone.',
  done: 'Nothing you reviewed was merged or closed in the last 7 days.',
};

/** A tab with no rows: none read, none there, or none that match the filter, with the way to clear it. */
export function QueueEmpty(props: {
  tab: QueueTab;
  /** No project gave an answer, so nothing is known to be empty. */
  unread: boolean;
  /** Some of a project's pull requests did not read, so one of those may need me. */
  missing: boolean;
  query: string;
  onClear: () => void;
}) {
  const query = props.query.trim();
  return (
    <div data-testid="queue-empty" className="h-64">
      {props.unread ? (
        <CenteredState message="No project's pull requests could be read. Below is what each one needs." />
      ) : query ? (
        <CenteredState
          message={`No pull request here matches "${query}".`}
          action={
            <Button size="sm" variant="outline" onClick={props.onClear}>
              Clear the filter
            </Button>
          }
        />
      ) : (
        <CenteredState
          message={
            props.missing && props.tab === 'all'
              ? 'No pull request that could be read needs you. Below is what could not.'
              : NOTHING[props.tab]
          }
        />
      )}
    </div>
  );
}
