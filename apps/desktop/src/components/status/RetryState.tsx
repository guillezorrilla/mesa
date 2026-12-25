import { Button } from '../ui/button';
import { CenteredState } from './CenteredState';

/** A read that failed, in the middle of the space of what it was to show: why, and Try again. */
export function RetryState(props: { message: string; onRetry: () => void }) {
  return (
    <CenteredState
      alert
      message={props.message}
      action={
        <Button size="sm" variant="outline" onClick={props.onRetry}>
          Try again
        </Button>
      }
    />
  );
}
