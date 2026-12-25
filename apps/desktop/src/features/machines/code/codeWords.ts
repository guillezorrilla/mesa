import type { CodeProject, MachineCode } from '@mesa/core';

/** The projects git there cannot read now. */
export const unreadOf = (hosts: MachineCode['hosts']) =>
  hosts.flatMap(({ projects }) => projects.filter(({ ok }) => !ok));

/** Git there still has none to put on commits: this Mac has none to give, or it did not take it. */
export const asksName = ({ identity }: MachineCode) => !identity.name || !identity.email;

/** Nothing is left for the person to do. */
export const isConnected = (code: MachineCode) =>
  unreadOf(code.hosts).length === 0 &&
  code.hosts.every(({ id, state }) => !id || state === 'signed-in') &&
  !asksName(code);

/** Why git on `machine` does not get to a project at `host`, and what to do about it. */
export const whyOf = (project: CodeProject, host: string, machine: string): string => {
  const { why, alias, aliasOf } = project;
  switch (why) {
    case 'not-signed-in':
      return 'It waits for the sign-in.';
    case 'ended':
      return 'The sign-in has ended. Sign in again.';
    case 'own-way':
      return `Git has another way to ${host} for this one, which does not work. Look at its address, and at git's settings on ${machine}.`;
    case 'no-access':
      return `No account here can read it at ${host}.`;
    case 'alias':
      return `Its address says ${alias}${aliasOf ? `, which is ${aliasOf} in this Mac's SSH config` : ''}. ${machine} does not know that name. Add it to ~/.ssh/config there with a key of its own, or change the address.`;
    case 'no-button':
      return `Mesa has no sign-in for ${host}. Set git up for it in a terminal on ${machine}.`;
    default:
      return `${host} did not answer.`;
  }
};
