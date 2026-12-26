import type { JoinedLibrary, OwnCopy, ProposalStands } from '@mesa/core';

/** What a person needs before a library of theirs can be at Bitbucket. */
export const BITBUCKET_NEEDS =
  "Bitbucket needs twg, Atlassian's own tool, on this Mac (brew install atlassian/twg/twg), signed in with twg login, and a Bitbucket token for it (twg setup bitbucket). The sign-in takes an Atlassian account with a Jira or Confluence site: one that has Bitbucket alone cannot sign in.";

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

/** Who approved `version`, or no more than that Mesa could not find it out. */
export const approvedWords = (
  { way }: Pick<JoinedLibrary, 'way'>,
  version: { number: number; approver: string | null },
) =>
  version.approver
    ? `approved by ${version.approver}`
    : version.number === 1
      ? 'the first version'
      : way === 'signed'
        ? 'approved by its author alone'
        : 'no approval that Mesa could confirm';

/** Whether `copy` has to be read before it can be used, written to or sent. */
export const toRead = (copy: OwnCopy) => copy.unread || copy.behind;
