/** Whether a percent counts what is used or what is left (`appearance.statusBarPercent`). */
export type PercentShown = 'used' | 'remaining';

/** The share a bar fills: of what is used, or of what is left. */
export const shownValue = (percent: number, shown: PercentShown) =>
  shown === 'used' ? percent : 100 - percent;

/** `38%`, as the number beside a bar. */
export const shownPercent = (percent: number, shown: PercentShown) =>
  `${Math.round(shownValue(percent, shown))}%`;

/** What the number counts, in a word: `used` or `left`. */
export const shownWord = (shown: PercentShown) => (shown === 'used' ? 'used' : 'left');

/** `38% used` or `62% left`. */
export const percentText = (percent: number, shown: PercentShown) =>
  `${shownPercent(percent, shown)} ${shownWord(shown)}`;
