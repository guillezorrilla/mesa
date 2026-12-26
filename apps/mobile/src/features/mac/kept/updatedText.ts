import { relativeAgo } from '@mesa/core/phone';

/** How old a kept answer is: "Updated 3 min ago". */
export const updatedText = (at: number, now: number) =>
  `Updated ${relativeAgo(new Date(at).toISOString(), now).replace(/m ago$/, ' min ago')}`;
