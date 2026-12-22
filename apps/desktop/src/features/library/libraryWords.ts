import type { JoinedLibrary, LibraryHost, OwnCopy, ProposalStands } from '@mesa/core';

const STANDS: Record<ProposalStands, string> = {
  open: 'waits for an approval',
  approved: 'is approved, and waits to be merged',
  changes: 'was asked to change',
  merged: 'is merged',
  closed: 'was closed',
};

/** How the pull request of `copy` stands, when it was sent. */
export const standsWords = (copy: OwnCopy) =>
  copy.sent === null
    ? undefined
    : `Pull request ${copy.sent} ${copy.stands ? STANDS[copy.stands] : 'is open'}.`;

/** Who approved `version`, as the host says it. */
export const approvedWords = (
  { way, host }: Pick<JoinedLibrary, 'way' | 'host'>,
  version: { number: number; approver: string | null },
) =>
  version.approver
    ? `approved by ${version.approver}`
    : version.number === 1
      ? 'the first version'
      : way === 'signed'
        ? 'approved by its author alone'
        : `${host} names no approver`;

/** What a person sets at the host so that every change needs an approval. */
export const APPROVAL_RULE: Record<LibraryHost, string> = {
  GitHub:
    'Add a rule for the branch main that requires a pull request with one approval. For a private repository that needs a paid plan.',
  Bitbucket:
    'For the branch main, let nobody write to it directly, ask for one approval, and prevent a merge with unresolved merge checks. The last needs the Premium plan: without it Bitbucket only warns.',
};

/** Whether `copy` has to be read before it can be used, written to or sent. */
export const toRead = (copy: OwnCopy) => copy.unread || copy.behind;
