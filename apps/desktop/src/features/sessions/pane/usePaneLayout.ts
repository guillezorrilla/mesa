import { readKept, useKept } from '@/lib/keptValue';
import { clampWidth } from '@/lib/window/useKeptWidth';
import { useWindowWidth } from '@/lib/window/useWindowWidth';

/** The pane's width bounds beside the session, which always keeps SESSION_MIN pixels. */
const PANE_WIDTH = { min: 360, max: 1600, initial: 560, step: 32 };
/** The column's while it holds a list of files, which reads well slimmer than a panel. */
const LIST_WIDTH = { min: 260, max: 800, initial: 320, step: 32 };
/** The column's while another panel stands beside the file area, which has what is read. */
const BESIDE_WIDTH = { ...PANE_WIDTH, initial: PANE_WIDTH.min };
/** The file area's, between the session and the column. */
export const AREA_WIDTH = { min: 360, max: 1600, initial: 640, step: 32 };
export const SESSION_MIN = 376;
/** A window narrower than this has no room for the session and the pane: the pane takes its place. */
const NARROW = 1000;
/** The sidebar's width, which the three share the window with. */
const SIDEBAR = 264;

/**
 * Where the side pane sits: the widths of its column and its file area and whether it is over the
 * whole session area, each kept per project, and its side, kept for all. The column has one width
 * for every panel, a slimmer one for its files (`list`), and one for a panel beside the file area.
 * A project with no width yet starts from the one its Logs panel had, else the Diff's, from when
 * each panel kept its own.
 */
export function usePaneLayout(
  project: string | undefined,
  shows: { area: boolean; column: boolean; list: boolean },
) {
  const key = project ?? '';
  const [kept, keepWidth] = useKept(`mesa.pane.width.${key}`);
  const [keptList, keepList] = useKept(`mesa.files.width.${key}`);
  const [keptBeside, keepBeside] = useKept(`mesa.pane.beside.width.${key}`);
  const [keptArea, keepArea] = useKept(`mesa.area.width.${key}`);
  const [full, keepFull] = useKept(`mesa.pane.full.${key}`);
  const [side, keepSide] = useKept('mesa.pane.side');
  const [orientation, keepOrientation] = useKept('mesa.pane.orientation');
  const room = useWindowWidth();
  const slim = room < NARROW;
  const panel = Number(
    kept ?? readKept(`mesa.logs.width.${key}`) ?? readKept('mesa.diff.width') ?? PANE_WIDTH.initial,
  );
  const [bounds, width, keep] = shows.list
    ? [LIST_WIDTH, Number(keptList), keepList]
    : shows.area
      ? [BESIDE_WIDTH, Number(keptBeside), keepBeside]
      : [PANE_WIDTH, panel, keepWidth];
  // No room for the session, the file area and the column, each at its slimmest.
  const all = SIDEBAR + SESSION_MIN + AREA_WIDTH.min + bounds.min;
  const tight = room < all;
  const area = Number(keptArea ?? kept);
  return {
    /** The column's. */
    width: width ? clampWidth(bounds, width) : bounds.initial,
    bounds,
    resize: (next: number) => keep(String(clampWidth(bounds, next))),
    areaWidth: area ? clampWidth(AREA_WIDTH, area) : AREA_WIDTH.initial,
    resizeArea: (next: number) => keepArea(String(clampWidth(AREA_WIDTH, next))),
    full: full === 'true',
    setFull: (on: boolean) => keepFull(on ? 'true' : undefined),
    vertical: orientation !== 'horizontal',
    setVertical: (on: boolean) => keepOrientation(on ? undefined : 'horizontal'),
    left: side === 'left',
    setLeft: (on: boolean) => keepSide(on ? 'left' : undefined),
    narrow: slim || (tight && shows.area && shows.column),
    /** One of the file area and the column at a time. */
    slim,
  };
}

export type PaneLayout = ReturnType<typeof usePaneLayout>;
