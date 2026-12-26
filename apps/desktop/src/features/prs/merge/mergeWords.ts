import type { PrDetail, PrMergeMethod } from '@mesa/core';
import { counted, PR_CLIS } from '@mesa/core/browser';

/** What asking to merge reads of a pull request. */
export type Mergeable = Pick<
  PrDetail,
  | 'project'
  | 'provider'
  | 'number'
  | 'title'
  | 'url'
  | 'base'
  | 'headSha'
  | 'checks'
  | 'checkList'
  | 'conflict'
  | 'threads'
  | 'merge'
>;

function checksSay({ checks, checkList }: Mergeable) {
  const passed = checkList.filter((check) => check.state === 'passing').length;
  switch (checks) {
    case 'passing':
      return passed ? `${counted(passed, 'check')} passed.` : 'Its checks pass.';
    case 'failing':
      return 'Its checks are failing.';
    case 'pending':
      return 'Its checks are still running.';
    default:
      return 'It has no checks.';
  }
}

function threadsSay({ threads }: Mergeable) {
  const open = threads.filter((thread) => !thread.resolved).length;
  if (!open) return 'No comment is open.';
  return `${counted(open, 'comment')} ${open === 1 ? 'is' : 'are'} still open.`;
}

const WAYS: Record<PrMergeMethod, string> = {
  squash: 'It goes in as one squashed commit',
  merge: 'It goes in as a merge commit',
  rebase: 'Its commits go in rebased, with no merge commit',
  'fast-forward': 'It goes in as a fast-forward, with no merge commit',
};

function wayOf(pr: Mergeable, method: PrMergeMethod | undefined) {
  const host = PR_CLIS[pr.provider].name;
  if (!method) return `${host} did not say how it goes in, so Mesa asks again as it merges.`;
  const usual = method === pr.merge?.method;
  return `${WAYS[method]}${usual ? `, the default of ${pr.project} on ${host}` : ''}.`;
}

/** What to know before `pr` is merged with `method`, or with `auto` once GitHub finds it ready. */
export function mergeSays(pr: Mergeable, method: PrMergeMethod | undefined, auto: boolean) {
  const when = auto
    ? 'GitHub merges it once its required checks and reviews pass.'
    : 'This cannot be undone from Mesa.';
  return [checksSay(pr), threadsSay(pr), wayOf(pr, method), when].join(' ');
}

/** Why it cannot be merged yet, a sentence each; auto-merge is what waits for the rules. */
export const heldBy = (pr: Mergeable, auto: boolean) => [
  ...(pr.conflict ? [`It conflicts with ${pr.base}.`] : []),
  ...(auto ? [] : (pr.merge?.blocked ?? [])),
];
