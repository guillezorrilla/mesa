import type { SignInState } from './useSignIn';

const REASONS: Record<string, string> = {
  install: 'It could not be installed.',
  checksum: 'The download is not what its maker published, so it was not installed.',
  'no-page': 'It gave no sign-in page that Mesa knows.',
  refused: 'It did not sign in.',
  'timed-out': 'The sign-in took too long.',
  unseen: 'The machine does not show it as signed in yet.',
  lost: 'The connection ended before the sign-in did.',
  asks: 'It asks something that Mesa has no answer for.',
  terms: 'Its terms come first.',
  settings: "The machine's settings could not be written.",
  same: 'That account was signed in already. Sign in to the other one at github.com in your browser, then try again.',
  old: 'The GitHub program there is too old for two accounts. Update gh on the machine, then try again.',
};

/** Why a sign-in did not come to its end. */
export const reasonOf = (reason: string | null) => REASONS[reason ?? ''] ?? REASONS.refused;

/** Why a token was not taken. Bitbucket says the same of one without permissions as of a wrong one, mostly. */
export const notTaken = (lacks: string | null | undefined) => {
  if (lacks === 'scopes')
    return 'That token has no permissions. Press "Create API token with scopes" and make another.';
  if (lacks) return `That token does not have ${lacks}. Make another with all of these.`;
  return 'That email and token were not accepted. Look at both. A token made without scopes does not work either: make one with "Create API token with scopes".';
};

/** What it does while the person waits. */
export const BUSY: Partial<Record<SignInState['at'], string>> = {
  starting: 'Starting',
  installing: 'Installing it first. This takes a minute or two.',
  checking: 'Signing in',
};
