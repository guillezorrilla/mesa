import { lightTerminalOptions, type TerminalColors } from '@mesa/core/browser';

/** xterm's theme and contrast for `palette`: a light one also reads a dark agent's colors well. */
export const xtermColors = (palette: TerminalColors) => {
  const { extendedAnsi, minimumContrastRatio } = lightTerminalOptions(palette);
  return { theme: { ...palette, extendedAnsi }, minimumContrastRatio };
};
