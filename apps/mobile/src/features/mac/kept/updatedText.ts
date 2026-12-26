import { relativeAgo } from '@mesa/core/phone';

/** How old a kept answer is, "Updated 3 min ago"; `name` names its Mac among several. */
export const updatedText = (at: number, now: number, name?: string) => {
  const ago = relativeAgo(new Date(at).toISOString(), now).replace(/m ago$/, ' min ago');
  return name ? `${name} updated ${ago}` : `Updated ${ago}`;
};
