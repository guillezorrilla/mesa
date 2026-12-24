import { useSyncExternalStore } from 'react';
import { readKept, useKept } from '@/lib/keptValue';
import { clampWidth } from '@/lib/window/useKeptWidth';

/** The pane's width bounds beside the session, which always keeps SESSION_MIN pixels. */
export const PANE_WIDTH = { min: 360, max: 1600, initial: 560, step: 32 };
/** The column's while it holds a list of files, which reads well slimmer than a panel. */
export const LIST_WIDTH = { min: 260, max: 800, initial: 320, step: 32 };
/** The file area's, between the session and the column. */
export const AREA_WIDTH = { min: 360, max: 1600, initial: 640, step: 32 };
export const SESSION_MIN = 376;
/** A window narrower than this has no room for the session and the pane: the pane takes its place. */
const NARROW = 1000;
/** The sidebar's width, which the three share the window with. */
const SIDEBAR = 264;

const onResize = (changed: () => void) => {
  window.addEventListener('resize', changed);
  return () => window.removeEventListener('resize', changed);
};

/**
 * Where the side pane sits: the widths of its column and its file area and whether it is over the
 * whole session area, each kept per project, and its side, kept for all. The column has one width
 * for every panel and a slimmer one for its files (`list`). A project with no width yet starts
 * from the one its Logs panel had, else the Diff's, from when each panel kept its own.
 */
export function usePaneLayout(
  project: string | undefined,
  shows: { area: boolean; column: boolean; list: boolean },
) {
  const key = project ?? '';
  const [kept, keepWidth] = useKept(`mesa.pane.width.${key}`);
  const [keptList, keepList] = useKept(`mesa.files.width.${key}`);
  const [keptArea, keepArea] = useKept(`mesa.area.width.${key}`);
  const [full, keepFull] = useKept(`mesa.pane.full.${key}`);
  const [side, keepSide] = useKept('mesa.pane.side');
  const slim = useSyncExternalStore(onResize, () => window.innerWidth < NARROW);
  const panel = Number(
    kept ?? readKept(`mesa.logs.width.${key}`) ?? readKept('mesa.diff.width') ?? PANE_WIDTH.initial,
  );
  const bounds = shows.list ? LIST_WIDTH : PANE_WIDTH;
  // No room for the session, the file area and the column, each at its slimmest.
  const all = SIDEBAR + SESSION_MIN + AREA_WIDTH.min + bounds.min;
  const tight = useSyncExternalStore(onResize, () => window.innerWidth < all);
  const width = shows.list ? Number(keptList) : panel;
  const area = Number(keptArea ?? kept);
  const keep = shows.list ? keepList : keepWidth;
  return {
    /** The column's. */
    width: width ? clampWidth(bounds, width) : bounds.initial,
    bounds,
    resize: (next: number) => keep(String(clampWidth(bounds, next))),
    areaWidth: area ? clampWidth(AREA_WIDTH, area) : AREA_WIDTH.initial,
    resizeArea: (next: number) => keepArea(String(clampWidth(AREA_WIDTH, next))),
    full: full === 'true',
    setFull: (on: boolean) => keepFull(on ? 'true' : undefined),
    left: side === 'left',
    setLeft: (on: boolean) => keepSide(on ? 'left' : undefined),
    narrow: slim || (tight && shows.area && shows.column),
    /** One of the file area and the column at a time. */
    slim,
  };
}

export type PaneLayout = ReturnType<typeof usePaneLayout>;
