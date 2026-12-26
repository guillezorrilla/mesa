import type { PrDetail } from '@mesa/core';
import { counted } from '@mesa/core/browser';

/** How many of a pull request's checks fail. */
export const failingChecks = ({ checkList }: Pick<PrDetail, 'checkList'>) =>
  checkList.filter(({ state }) => state === 'failing').length;

/** How a pull request's checks stand, by the read of it: core gives no state when it has none. */
export const checksOf = (pr: Pick<PrDetail, 'checks' | 'checkList'>) => ({
  state: pr.checks ?? ('none' as const),
  failing: failingChecks(pr),
});

/** "2 checks fail". */
export const failWords = (failing: number) =>
  `${counted(failing, 'check')} ${failing === 1 ? 'fails' : 'fail'}`;
