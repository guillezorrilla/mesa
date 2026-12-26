import type { PrRow } from '@mesa/core';

type Turn = PrRow['turn'];

/** The queue's groups in the order they are read, by whose turn it is (CONTEXT.md, Review bucket). */
const GROUPS = {
  you: 'Your turn',
  ready: 'Ready to merge',
  waiting: 'Waiting on others',
  done: 'Done this week',
  mine: 'Yours',
} as const satisfies Record<Turn, string>;
/** Every turn of the ones others wrote. */
const TURNS = ['you', 'ready', 'waiting', 'done'] as const satisfies readonly Turn[];

/** The tabs over the queue, and the turns each one shows. */
const TABS = {
  all: { label: 'All', turns: TURNS },
  you: { label: 'Your turn', turns: ['you'] },
  waiting: { label: 'Waiting', turns: ['ready', 'waiting'] },
  done: { label: 'Done', turns: ['done'] },
  mine: { label: 'Yours', turns: ['mine'] },
  /** The ones not for me too: one project's, read when it is opened. */
  everyone: { label: 'Everyone', turns: TURNS },
} as const satisfies Record<string, { label: string; turns: readonly Turn[] }>;

export type QueueTab = keyof typeof TABS;

/** A group with its pull requests, in the order `mesa prs` gave them. */
export type QueueGroup = { turn: Turn; title: string; prs: PrRow[] };

/** `pr` has `query` in its title, author, branch or number. */
const matches = (pr: PrRow, query: string) =>
  [pr.title, pr.author, pr.branch, `#${pr.number}`].some((text) =>
    text.toLowerCase().includes(query),
  );

/** Listed only for Everyone (`mesa prs --all`). */
const notForMe = (pr: PrRow) => pr.bucket === 'other' && pr.turn !== 'mine' && !pr.unsent;

/**
 * The rows that match `query`: each tab with its count, none for Everyone until it is opened, and the
 * groups of `tab` that have any.
 */
export function queueGroups(prs: readonly PrRow[], tab: QueueTab, query: string) {
  const typed = query.trim().toLowerCase();
  const found = typed ? prs.filter((pr) => matches(pr, typed)) : prs;
  const inTab = (key: QueueTab) => {
    const turns: readonly Turn[] = TABS[key].turns;
    return found.filter((pr) => turns.includes(pr.turn) && (key === 'everyone' || !notForMe(pr)));
  };
  const shown = inTab(tab);
  return {
    tabs: (Object.keys(TABS) as QueueTab[]).map((key) => ({
      key,
      label: TABS[key].label,
      count: key === 'everyone' && tab !== key ? undefined : inTab(key).length,
    })),
    groups: TABS[tab].turns
      .map(
        (turn): QueueGroup => ({
          turn,
          title: GROUPS[turn],
          prs: shown.filter((pr) => pr.turn === turn),
        }),
      )
      .filter((group) => group.prs.length > 0),
  };
}
