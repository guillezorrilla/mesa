import type { PrDetail } from '@mesa/core';
import { counted } from '@mesa/core/browser';

/** How many of a pull request's checks fail. */
export const failingChecks = ({ checkList }: Pick<PrDetail, 'checkList'>) =>
  checkList.filter(({ state }) => state === 'failing').length;

/** "2 checks fail". */
export const failWords = (failing: number) =>
  `${counted(failing, 'check')} ${failing === 1 ? 'fails' : 'fail'}`;
