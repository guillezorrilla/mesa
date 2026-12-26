import type { ReactNode } from 'react';
import { CenteredState } from './CenteredState';
import { RetryButton } from './RetryButton';
import { useSaidInPlace } from './Toast';

/** A read that failed, in the middle of the space of what it was to show: what, why, and Try again. */
export function RetryState(props: {
  title?: string;
  message: string;
  /** More that helps, after why. */
  hint?: ReactNode;
  onRetry: () => unknown;
  /** Another way to mend it, beside Try again. */
  action?: ReactNode;
}) {
  useSaidInPlace(props.message);
  return (
    <CenteredState
      alert
      title={props.title}
      message={
        <>
          {props.message}
          {props.hint && <span className="mt-1 block">{props.hint}</span>}
        </>
      }
      action={
        <>
          <RetryButton onRetry={props.onRetry} />
          {props.action}
        </>
      }
    />
  );
}
