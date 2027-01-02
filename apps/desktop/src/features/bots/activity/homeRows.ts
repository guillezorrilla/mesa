import type { ChatActivity, ChatItem } from '@mesa/core';
import { telling } from '@mesa/core/browser';
import type { ChatEntry, RunHeader } from './entryWords';

/** A row of a bot's Home chat. */
export type HomeRow =
  | { kind: 'message'; message: ChatItem }
  | { kind: 'entry'; entry: ChatEntry }
  /** A rule's run; `prompt` is what it typed. */
  | { kind: 'run'; run: RunHeader; prompt?: string; promptId?: string }
  /** A finished turn's work, before its reply. */
  | { kind: 'worked'; id: string; seconds: number; items: ChatItem[] };

/** How soon after its header a run's prompt is in the chat. */
const PROMPT_MS = 60_000;

const opens = (item: ChatItem) =>
  item.from === 'you' || item.from === 'command' || (item.from === 'agent' && !!item.reports);

/** `messages` with each finished turn's work folded, and when each row's last words were. */
function folded(messages: readonly ChatItem[], working: boolean) {
  const rows: { at: string; row: HomeRow }[] = [];
  let last = '';
  const push = (row: HomeRow, at: string | null | undefined) => {
    last = at ?? last;
    rows.push({ at: last, row });
  };
  const starts = messages.flatMap((item, at) => (at === 0 || opens(item) ? [at] : []));
  starts.forEach((start, turn) => {
    const items = messages.slice(start, starts[turn + 1]);
    const [first] = items;
    const body = first && opens(first) ? items.slice(1) : items;
    if (first && body.length < items.length) push({ kind: 'message', message: first }, first.at);
    const going = working && turn === starts.length - 1;
    const reply = body.at(-1)?.from === 'agent' ? body.at(-1) : undefined;
    const work = reply ? body.slice(0, -1) : body;
    const end = body.at(-1)?.at;
    // A second fold would hide what the agent said, a failure, diff or Crew card the Chat run leaves out.
    const exposed = work.some(
      (item) =>
        item.from === 'agent' ||
        (item.from === 'steps' &&
          item.steps.some(
            (step) => step.workers?.length || (step.visible && step.kind !== 'thought'),
          )),
    );
    if (going || exposed || !work.some((item) => item.from === 'steps')) {
      for (const message of body) push({ kind: 'message', message }, message.at);
      return;
    }
    const took = (Date.parse(end ?? '') - Date.parse(first?.at ?? '')) / 1000;
    const id = `worked:${work[0]?.id}`;
    push({ kind: 'worked', id, seconds: Math.max(0, took || 0), items: work }, end);
    if (reply) push({ kind: 'message', message: reply }, reply.at);
  });
  return rows;
}

/**
 * A bot's Home chat as rows, oldest first: its messages, what happened to its items between them,
 * a header where a run of a rule starts, in the place of the prompt it typed, and each finished
 * turn's work folded before its reply.
 */
export function homeRows(
  messages: readonly ChatItem[],
  activity: readonly ChatActivity[],
  working: boolean,
): HomeRow[] {
  const runs = activity.filter((each): each is RunHeader => each.kind === 'run');
  const entries = telling(
    activity.filter((each): each is ChatEntry => each.kind !== 'run'),
    ({ item }) => item.id,
  );
  const waiting = [...runs, ...entries].sort((a, b) => a.at.localeCompare(b.at));
  const rows: HomeRow[] = [];
  const place = (upTo?: string) => {
    while (waiting[0] && (upTo === undefined || waiting[0].at <= upTo)) {
      const [next] = waiting.splice(0, 1);
      if (next?.kind === 'run') rows.push({ kind: 'run', run: next });
      else if (next) rows.push({ kind: 'entry', entry: next });
    }
  };
  for (const { at, row } of folded(messages, working)) {
    place(at);
    const before = rows.at(-1);
    if (
      row.kind === 'message' &&
      row.message.from === 'you' &&
      before?.kind === 'run' &&
      before.prompt === undefined &&
      Date.parse(at) - Date.parse(before.run.at) < PROMPT_MS
    ) {
      before.prompt = row.message.text;
      before.promptId = row.message.turnId ?? row.message.id;
    } else rows.push(row);
  }
  place();
  return rows;
}

/** The rows of run `id`: from its header to the next run or the person's next message. */
export function runRows(rows: readonly HomeRow[], id: string) {
  const start = rows.findIndex((row) => row.kind === 'run' && row.run.id === `run:${id}`);
  if (start < 0) return undefined;
  const length = rows
    .slice(start + 1)
    .findIndex(
      (row) => row.kind === 'run' || (row.kind === 'message' && row.message.from === 'you'),
    );
  return rows.slice(start, length < 0 ? undefined : start + 1 + length);
}
