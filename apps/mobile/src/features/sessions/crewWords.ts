import type { PhoneRow } from '@mesa/core/phone';
import { groupOf, stateWords } from './sessionState';

type Stated = Pick<PhoneRow, 'state'>;

/** A worker's state in one word on its parent's block: "Asks", "Working"; a newer Mac's as it is. */
export const workerWord = ({ state }: Stated) =>
  groupOf(state) === 'needs-you' ? 'Asks' : stateWords(state);

/** The words a crew's counts are said in, the most urgent first; any other word comes last. */
const ORDER = ['asks', 'failed', 'working', 'queued', 'done'];
const rank = (word: string) => (ORDER.includes(word) ? ORDER.indexOf(word) : ORDER.length);

/** A crew in the order its counts are said, for the marks beside them. */
export const byUrgency = <W extends Stated>(workers: readonly W[]) =>
  [...workers].sort(
    (a, b) => rank(workerWord(a).toLowerCase()) - rank(workerWord(b).toLowerCase()),
  );

/** A crew's states counted in words: "1 asks, 2 working, 1 done". */
export function crewCounts(workers: readonly Stated[]) {
  const counts = new Map<string, number>();
  for (const worker of workers) {
    const word = workerWord(worker).toLowerCase();
    counts.set(word, (counts.get(word) ?? 0) + 1);
  }
  return [...counts]
    .sort(([a], [b]) => rank(a) - rank(b))
    .map(([word, count]) => `${count} ${word === 'asks' && count > 1 ? 'ask' : word}`)
    .join(', ');
}

/** How many workers a coordinator has, in words. */
export const workersText = (count: number) => `${count} ${count === 1 ? 'worker' : 'workers'}`;
