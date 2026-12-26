import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { useCommand } from './useCommand';

/** The profile's text sizes in px: a diff's lines, and the rows of a list of files. */
export function useTextSizes() {
  const { diffFontSize, fileTreeFontSize } =
    useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  return { diff: diffFontSize, tree: fileTreeFontSize };
}
