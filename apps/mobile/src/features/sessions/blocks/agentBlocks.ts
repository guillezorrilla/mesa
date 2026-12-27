import type { PhoneGate, PhoneRow } from '@mesa/core/phone';
import { matchesFilter, type RowFilter } from '../agentRows';
import { GROUP_TITLES, type Group, groupOf, needsYou } from '../sessionState';
import { workerState } from './crewWords';

// The Agents tab's rows as blocks: a coordinator with the workers that report to it reads as one
// (CONTEXT.md, Crew), placed by its most urgent member; any other session is a block of its own.

type Row = PhoneRow & { mac?: string };

/** A session, and the listed sessions under it; `found` when a filter matched only one of those. */
export type Block<R extends Row = Row> = { row: R; workers: R[]; found?: boolean };

/** The groups, most urgent first. */
const GROUPS: Group[] = ['needs-you', 'working', 'done'];

const keyOf = (mac: string | undefined, id: string) => `${mac ?? ''}:${id}`;

/** A block's key in a list: its Mac and its first session. */
export const blockKey = ({ row }: Block) => keyOf(row.mac, row.id);

type CrewPicks = {
  filter: string;
  normal: ReadonlyMap<string, boolean>;
  found: ReadonlyMap<string, boolean>;
};

/** Folding a crew opened by a worker match lasts only until the filter changes. */
export function crewPicks(
  { query, project, mac, unreadOnly }: RowFilter,
  last?: CrewPicks,
): CrewPicks {
  const filter = JSON.stringify([query, project, mac, unreadOnly]);
  return last?.filter === filter
    ? last
    : { filter, normal: last?.normal ?? new Map(), found: new Map() };
}

/**
 * The rows as blocks, in the rows' order: each under the topmost listed session it reports to on
 * its Mac, so a worker's own worker joins the same block; on its own with no parent listed, as
 * from an older Mac, which names none.
 */
export function blocksOf<R extends Row>(rows: readonly R[]): Block<R>[] {
  const byKey = new Map(rows.map((row) => [keyOf(row.mac, row.id), row]));
  const topOf = (row: R) => {
    const seen = new Set([row]);
    let top = row;
    for (;;) {
      const parent = top.parent && byKey.get(keyOf(row.mac, top.parent));
      if (!parent) return top;
      // Two that name each other have no top: each stands alone rather than neither showing.
      if (seen.has(parent)) return row;
      seen.add(parent);
      top = parent;
    }
  };
  const blocks = new Map(rows.map((row) => [row, { row, workers: [] as R[] }]));
  for (const row of rows) {
    const top = topOf(row);
    if (top === row) continue;
    blocks.get(top)?.workers.push(row);
    blocks.delete(row);
  }
  return [...blocks.values()];
}

/** The blocks with a session `filter` keeps, each whole, so a found worker shows under its parent. */
export const filterBlocks = <R extends Row>(blocks: readonly Block<R>[], filter: RowFilter) =>
  blocks.flatMap((block): Block<R>[] => {
    if (matchesFilter(block.row, filter)) return [block];
    return block.workers.some((row) => matchesFilter(row, filter))
      ? [{ ...block, found: true }]
      : [];
  });

const members = <R extends Row>(block: Block<R>) => [block.row, ...block.workers];

/** How many of the rows wait on the person. */
const waiting = (rows: readonly PhoneRow[]) =>
  rows.filter((row) => needsYou(workerState(row))).length;

/** The group of a block's most urgent member, and when the latest of those entered its state. */
function placeIn(block: Block) {
  const states = members(block).map((row) => groupOf(workerState(row)));
  const group = GROUPS.find((each) => states.includes(each)) ?? 'done';
  const since = members(block)
    .filter((_, index) => states[index] === group)
    .map((row) => Date.parse(row.since));
  return { group, since: Math.max(...since) };
}

/**
 * Needs you (open decision gates first, whatever the filter: each waits on the person), Working,
 * Done, each block in its most urgent member's group, the latest active first, then by id; empty
 * groups left out. Needs you counts what waits, each worker once; the others count their blocks.
 */
export function groupBlocks<R extends Row, G extends PhoneGate>(
  blocks: readonly Block<R>[],
  gates: readonly G[] = [],
) {
  const placed = blocks
    .map((block) => ({ block, ...placeIn(block) }))
    .sort((a, b) => b.since - a.since || (a.block.row.id < b.block.row.id ? -1 : 1));
  return GROUPS.map((key) => {
    const own = placed.filter((each) => each.group === key).map((each) => each.block);
    const held = key === 'needs-you' ? gates : [];
    return {
      key,
      title: GROUP_TITLES[key],
      count: key === 'needs-you' ? needsYouCount(own.flatMap(members), held) : own.length,
      data: [...held, ...own] as (G | Block<R>)[],
    };
  }).filter((section) => section.data.length);
}

/** How many wait on the person, whatever the filter: each open gate, and each waiting session once. */
export const needsYouCount = (rows: readonly PhoneRow[], gates: readonly PhoneGate[]) =>
  gates.length + waiting(rows);

/** Whether a Needs you item is a decision gate rather than a block of sessions. */
export const isGate = <G extends PhoneGate>(item: Block | G): item is G => 'question' in item;
