import type { StaleWorktree } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { type Message, said, warningOf } from '@/components/status/Toast';
import { removedText } from '../finished/totals';
import type { Removal } from './removeFinished';

/** What a removal of `rows` and `lost` registrations did and did not do, for its toast. */
export function removalMessage(props: {
  rows: readonly StaleWorktree[];
  lost: number;
  removal: Removal;
  /** Why the lost registrations were not forgotten. */
  notForgotten?: string;
  /** Whether the dialog is open, which says in its row why one stayed. */
  open: boolean;
}): Message | undefined {
  const { rows, lost, notForgotten } = props;
  const { removed, failed, error } = props.removal;
  const gone = removed?.rows ?? [];
  const done = [
    ...(removed && gone.length > 0 ? [removedText(gone.length, removed.freedBytes)] : []),
    ...(lost > 0 && notForgotten === undefined
      ? [`${gone.length > 0 ? 'forgot' : 'Forgot'} ${counted(lost, 'lost registration')}`]
      : []),
  ].join('; ');
  const branchOf = (path: string) => rows.find((row) => row.path === path)?.branch ?? path;
  const warning = [
    ...(error ? [error] : []),
    ...(notForgotten ? [notForgotten] : []),
    ...gone.flatMap((row) =>
      row.branchKept ? [`kept branch ${row.branch}: ${row.branchKept}`] : [],
    ),
    ...(props.open
      ? []
      : Object.entries(failed).map(([path, why]) => `${branchOf(path)} stays: ${why}`)),
  ].join('; ');
  return done ? said(done, { warning }) : warningOf({ warning });
}
