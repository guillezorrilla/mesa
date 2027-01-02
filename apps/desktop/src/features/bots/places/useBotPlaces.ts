import type { Bot, Config, GroupRow } from '@mesa/core';
import { DEFAULT_SHORTCUTS } from '@mesa/core/browser';
import { useRef, useState } from 'react';
import { type CommandState, useRun } from '@/lib/calls/useCommand';
import { useKeptLive, writeKept } from '@/lib/keptValue';
import { botOrder, rowsOf, withPins } from './botOrder';

const FOLDED = 'mesa.sidebar.bots.folded';

/** The projects kept as folded; none when what is kept does not read. */
const foldedOf = (kept: string | undefined): string[] => {
  try {
    const read: unknown = JSON.parse(kept ?? '[]');
    return Array.isArray(read) ? read.filter((each) => typeof each === 'string') : [];
  } catch {
    return [];
  }
};

/**
 * Where each bot is in the sidebar: the pinned and their order (mesa bots pins), the groups by
 * project (`sidebar.botsByProject`) and which are folded, each kept, and the keys that go to one.
 */
export function useBotPlaces(
  bots: readonly Bot[],
  groups: readonly Pick<GroupRow, 'team' | 'members'>[],
  read: Pick<CommandState<Bot[]>, 'mutate' | 'refresh'>,
  config: Pick<CommandState<Config>, 'data' | 'refreshEverywhere'>,
) {
  const run = useRun();
  const kept = useKeptLive(FOLDED);
  const [picked, setPicked] = useState<boolean>();
  const saving = useRef({ last: Promise.resolve(), asked: 0 });
  const byProject = picked ?? config.data?.sidebar?.botsByProject ?? false;
  const folded = foldedOf(kept);
  // A team's bots are under it, but for one that is pinned.
  const teamed = new Set(groups.flatMap(({ team, members }) => (team ? members : [])));
  const own = bots.filter(({ name, pin }) => pin !== undefined || !teamed.has(name));
  const order = botOrder(own, byProject, folded);
  return {
    byProject,
    order,
    /** The bots the keys 1 to 9 go to, in order, then the rest with a row. */
    rows: rowsOf(order),
    shortcuts: config.data?.shortcuts ?? DEFAULT_SHORTCUTS,
    setByProject: async (on: boolean) => {
      setPicked(on);
      await run('config.set', { path: 'sidebar.botsByProject', value: on });
      await config.refreshEverywhere();
      setPicked(undefined);
    },
    toggleFold: (project = '') => {
      const next = folded.includes(project)
        ? folded.filter((each) => each !== project)
        : [...folded, project];
      writeKept(FOLDED, next.length ? JSON.stringify(next) : undefined);
    },
    /** Pins the bots named `names` in that order and no other: shown at once, saved one at a time. */
    pin: (names: readonly string[]) => {
      read.mutate((all) => withPins(all, names));
      const save = saving.current;
      const id = ++save.asked;
      save.last = save.last.then(async () => {
        await run('bots.pins', { names });
        // Read before the last one is saved, the order would jump back.
        if (id === save.asked) await read.refresh();
      });
    },
  };
}
