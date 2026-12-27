import { agentLabel, type PhoneRow, projectLabel, reportedWorkerState } from '@mesa/core/phone';
import { rowTitle } from '../rowTitle';
import { needsYou, stateWords } from '../sessionState';

type Stated = Pick<PhoneRow, 'state' | 'report' | 'asking'>;

/** A live prompt still needs an answer even when the previous turn reported an outcome. */
export const workerState = (worker: Stated) =>
  needsYou(worker.state) ? worker.state : reportedWorkerState(worker);

/** A worker's state in one word on its parent's block: "Asks", "Working"; a newer Mac's as it is. */
export function workerWord(worker: Stated) {
  const state = workerState(worker);
  return needsYou(state) ? 'Asks' : stateWords(state);
}

/** The worker's visible and spoken details, naming a project only when it differs. */
export function workerLine(row: PhoneRow, parentProject: PhoneRow['project']) {
  const title = rowTitle(row.title);
  const project = row.project !== parentProject ? projectLabel(row.project) : undefined;
  const state = workerState(row);
  const word = workerWord(row);
  const label = [title, row.agent && agentLabel(row.agent), project, word, row.unread && 'unread']
    .filter(Boolean)
    .join(', ');
  return { title, project, state, word, label };
}

/** The words a crew's counts are said in, the most urgent first; any other word comes last. */
const ORDER = ['asks', 'failed', 'working', 'queued', 'done'];
const rank = (word: string) => (ORDER.includes(word) ? ORDER.indexOf(word) : ORDER.length);
const countWord = (worker: Stated) => workerWord(worker).toLowerCase();

/** A crew in the order its counts are said, for the marks beside them. */
export const byUrgency = <W extends Stated>(workers: readonly W[]) =>
  [...workers].sort((a, b) => rank(countWord(a)) - rank(countWord(b)));

/** A crew's states counted in words: "1 asks, 2 working, 1 done". */
export function crewCounts(workers: readonly Stated[]) {
  const counts = new Map<string, number>();
  for (const worker of workers) {
    const word = countWord(worker);
    counts.set(word, (counts.get(word) ?? 0) + 1);
  }
  return [...counts]
    .sort(([a], [b]) => rank(a) - rank(b))
    .map(([word, count]) => `${count} ${word === 'asks' && count > 1 ? 'ask' : word}`)
    .join(', ');
}

/** How many workers a coordinator has, in words. */
export const workersText = (count: number) => `${count} ${count === 1 ? 'worker' : 'workers'}`;
