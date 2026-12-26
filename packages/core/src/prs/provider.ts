/** Where a project's pull requests live, from its origin remote (CONTEXT.md, PR review). */
export type PrProvider = 'github' | 'bitbucket';

/**
 * The CLI Mesa reads and drafts through per provider: how to install it (with Homebrew, or by hand
 * without it), sign in, and, on Bitbucket, add the Bitbucket token `whoami` cannot see.
 */
export const PR_CLIS = {
  github: {
    name: 'GitHub',
    cli: 'gh',
    auth: ['auth', 'status'],
    install: 'brew install gh',
    manual: 'https://cli.github.com',
    signIn: 'gh auth login --web',
  },
  bitbucket: {
    name: 'Bitbucket',
    cli: 'twg',
    auth: ['whoami'],
    install: 'brew install atlassian/twg/twg',
    manual: 'bash <(curl -fsSL https://teamwork-graph.atlassian.com/cli/install)',
    signIn: 'twg login',
    connect: 'twg setup bitbucket',
  },
} as const satisfies Record<
  PrProvider,
  {
    name: string;
    cli: string;
    auth: string[];
    install: string;
    manual: string;
    signIn: string;
    connect?: string;
  }
>;
