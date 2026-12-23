import { useSyncExternalStore } from 'react';
import { readKept, useKept } from '@/lib/keptValue';
import { clampWidth } from '@/lib/window/useKeptWidth';

/** The pane's width bounds beside the session, which always keeps SESSION_MIN pixels. */
export const PANE_WIDTH = { min: 360, max: 1600, initial: 560, step: 32 };
export const SESSION_MIN = 256;
/** A window narrower than this has no room for both: the pane takes the session's place. */
const NARROW = 1000;

const onResize = (changed: () => void) => {
  window.addEventListener('resize', changed);
  return () => window.removeEventListener('resize', changed);
};

/**
 * Where the side pane sits: its width and whether it is over the whole session area, each kept per
 * project and the same for every panel, and its side, kept for all. A project with no width yet
 * starts from the one its Logs panel had, else the Diff's, from when each panel kept its own.
 */
export function usePaneLayout(project: string | undefined) {
  const key = project ?? '';
  const [kept, keepWidth] = useKept(`mesa.pane.width.${key}`);
  const [full, keepFull] = useKept(`mesa.pane.full.${key}`);
  const [side, keepSide] = useKept('mesa.pane.side');
  const narrow = useSyncExternalStore(onResize, () => window.innerWidth < NARROW);
  const width = Number(
    kept ?? readKept(`mesa.logs.width.${key}`) ?? readKept('mesa.diff.width') ?? PANE_WIDTH.initial,
  );
  return {
    width: width ? clampWidth(PANE_WIDTH, width) : PANE_WIDTH.initial,
    resize: (next: number) => keepWidth(String(clampWidth(PANE_WIDTH, next))),
    full: full === 'true',
    setFull: (on: boolean) => keepFull(on ? 'true' : undefined),
    left: side === 'left',
    setLeft: (on: boolean) => keepSide(on ? 'left' : undefined),
    narrow,
  };
}

export type PaneLayout = ReturnType<typeof usePaneLayout>;
