import type { ReactNode } from 'react';
import { CopyField } from '../controls/CopyField';
import { Notice } from './Notice';
import { useSaidInPlace } from './Toast';

/**
 * A read that failed: what failed, why, what fixes it (the command to copy, or the caller's own
 * fix), and Try again.
 */
export function RetryAlert(props: {
  title: string;
  message: string;
  fix?: string;
  /** Try again, when reading again can help. */
  onRetry?: () => unknown;
  className?: string;
  /** What fixes it, in place of Copy for `fix`. */
  children?: ReactNode;
}) {
  useSaidInPlace(props.message);
  return (
    <Notice title={props.title} onRetry={props.onRetry} className={props.className}>
      <p>{props.message}</p>
      {props.children ?? (props.fix && <CopyField value={props.fix} />)}
    </Notice>
  );
}
