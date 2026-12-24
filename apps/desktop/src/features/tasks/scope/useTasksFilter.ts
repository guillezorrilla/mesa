import type { ProviderId, TicketScope } from '@mesa/core';
import { GROUPINGS, type Grouping } from '@/features/tickets/list/groupTickets';
import { TRACKERS } from '@/features/tickets/tracker/trackers';
import { useKept } from '@/lib/keptValue';

/** A Tracker scope as it is kept: enough to name it before its tracker is read again. */
export type PickedScope = Pick<TicketScope, 'id' | 'name' | 'kind'>;
/** What a scope is narrowed to; a sprint keeps the board it was picked under. */
export type PickedInside = PickedScope & { board?: PickedScope };

/** The ways Tasks lays its tickets out, each with its name. */
export const LAYOUTS = { list: 'List', board: 'Board' } as const;
export type Layout = keyof typeof LAYOUTS;

type Kept = {
  tracker?: ProviderId;
  /** The scope picked last in each tracker. */
  scopes?: Partial<Record<ProviderId, PickedScope>>;
  /** A saved view's name, in place of a scope. */
  view?: string;
  grouping?: Grouping;
  layout?: Layout;
};

/** What `kept` holds, or nothing when it is not JSON of an object. */
function read<T extends object>(kept: string | undefined): Partial<T> {
  try {
    return (JSON.parse(kept ?? '{}') as Partial<T> | null) ?? {};
  } catch {
    return {};
  }
}

const picked = ({ id, name, kind }: TicketScope): PickedScope => ({
  id,
  name,
  ...(kind ? { kind } : {}),
});

/**
 * What Tasks lists, kept between visits: one tracker or all, the scope in it and what that is
 * narrowed to (each remembered, so going back to a team opens on its board), or a saved view in
 * their place; and what the list groups by and is laid out as.
 */
export function useTasksFilter() {
  const [kept, keep] = useKept('mesa.tasks.filter');
  const { grouping, layout, scopes = {}, ...now } = read<Kept>(kept);
  const tracker = now.tracker && now.tracker in TRACKERS ? now.tracker : undefined;
  const scope = tracker && !now.view ? scopes[tracker] : undefined;
  const [keptInside, keepInside] = useKept(scope && `mesa.tasks.inside.${scope.id}`);
  const inside = read<PickedInside>(keptInside);
  const by: Grouping = grouping && grouping in GROUPINGS ? grouping : 'status';
  const as: Layout = layout && layout in LAYOUTS ? layout : 'list';
  const set = (next: Kept) => keep(JSON.stringify({ grouping: by, layout: as, scopes, ...next }));
  /** `next` over the same tickets. */
  const show = (next: Kept) =>
    set({ ...(tracker ? { tracker } : {}), ...(now.view ? { view: now.view } : {}), ...next });
  const pickTracker = (next: ProviderId | undefined) => set(next ? { tracker: next } : {});
  return {
    tracker,
    scope,
    inside: inside.id ? (inside as PickedInside) : undefined,
    view: now.view,
    grouping: by,
    layout: as,
    pickTracker,
    /** Narrows to `next` in `of`, or with none to all of the tracker's. */
    pickScope: (of: ProviderId, next: TicketScope | undefined) => {
      const { [of]: _, ...others } = scopes;
      set({ tracker: of, scopes: next ? { ...scopes, [of]: picked(next) } : others });
    },
    pickInside: (next: TicketScope | undefined, board?: PickedScope) =>
      keepInside(next && JSON.stringify({ ...picked(next), ...(board ? { board } : {}) })),
    pickView: (view: string, of: ProviderId) => set({ tracker: of, view }),
    leaveView: () => pickTracker(tracker),
    group: (next: Grouping) => show({ grouping: next }),
    layAs: (next: Layout) => show({ layout: next }),
  };
}

export type TasksFilter = ReturnType<typeof useTasksFilter>;
