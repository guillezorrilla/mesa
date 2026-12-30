import type { ApiAskKind } from '@mesa/core/browser';

export const followUps = {
  code: {
    kind: 'investigate',
    label: 'Fix in code',
    prompt:
      'Trace this issue in the project. If confirmed, propose a code fix and a regression test for review. Do not edit files.',
  },
  request: {
    kind: 'investigate',
    label: 'Fix request',
    prompt:
      'Propose the smallest correction to this request for review. Do not change code or send the request.',
  },
  regression: {
    kind: 'tests',
    label: 'Generate regression test',
    prompt:
      'Propose a regression test for this exchange in the project. Check existing coverage and show the expected result before making changes.',
  },
} as const;

export type Mode = ApiAskKind | keyof typeof followUps;

export function followUp(mode: Mode, draft?: string): { kind: ApiAskKind; prompt?: string } {
  if (mode === 'code' || mode === 'request' || mode === 'regression') return followUps[mode];
  const fix =
    mode === 'ask' && /^\s*(please )?fix (it|this)( in (my )?code)?[.!?]?\s*$/i.test(draft ?? '');
  return { kind: fix ? 'investigate' : mode, prompt: undefined };
}
