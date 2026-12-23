import type { SignInStatus } from '@mesa/core';
import { command, commandWith } from '../spec';

/** Company sign-in (CONTEXT.md). `signIn.start` answers once the browser came back. */
export const signInCommands = {
  'signIn.status': commandWith<{ check?: boolean }, SignInStatus>(({ check }) => [
    'sign-in',
    'status',
    ...(check ? ['--check'] : []),
  ]),
  'signIn.start': command<SignInStatus>('sign-in'),
  'signIn.cancel': command<{ cancelled: boolean }>('sign-in', 'cancel'),
  'signIn.out': command<{ signedOut: boolean }>('sign-out'),
};
