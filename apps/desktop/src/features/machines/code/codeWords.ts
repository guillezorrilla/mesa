import type { CodeProject } from '@mesa/core';

/** Why git on `machine` does not get to a project at `host`, and what to do about it. */
export const whyOf = (
  project: CodeProject,
  host: string,
  machine: string,
  /** It has more than one account there. */
  several: boolean,
): string => {
  const { why, alias, aliasOf } = project;
  switch (why) {
    case 'not-signed-in':
      return 'It waits for the sign-in.';
    case 'ended':
      return 'The sign-in has ended. Sign in again.';
    case 'own-way':
      return `Git has another way to ${host} for this one, which does not work. Look at its address, and at git's settings on ${machine}.`;
    case 'no-access':
      return several
        ? 'None of these accounts can read it.'
        : `${host} has no such repository, or this account may not see it.`;
    case 'alias':
      return `Its address says ${alias}${aliasOf ? `, which is ${aliasOf} in this Mac's SSH config` : ''}. ${machine} does not know that name. Add it to ~/.ssh/config there with a key of its own, or change the address.`;
    case 'no-button':
      return `Mesa has no sign-in for ${host}. Set git up for it in a terminal on ${machine}.`;
    default:
      return `${host} did not answer.`;
  }
};
