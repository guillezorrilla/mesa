import { PR_CLIS } from '@mesa/core/browser';

/** Each provider by its name, and by what runs its checks. */
export const FORGE = {
  github: { name: PR_CLIS.github.name, checks: 'GitHub Actions' },
  bitbucket: { name: PR_CLIS.bitbucket.name, checks: 'Bitbucket Pipelines' },
} as const;
