import type { PhoneDetail, PhoneStep, ReplySegment } from '@mesa/core/phone';
import type { Outgoing } from '../compose/useSend';

/** One message in a session's conversation as the screen shows it, oldest first. */
export type ChatItem = {
  key: string;
  from: 'agent' | 'you';
  at: string | null;
  segments: ReplySegment[];
  /** The agent's reply's revision, to quote it. */
  reply?: string;
  footer?: Reply['footer'];
  streaming?: boolean;
  commandOutput?: string;
  /** Sent from this screen and still on its way. */
  sending?: boolean;
  /** What the agent did in one gap between messages, oldest first: a run of steps, not a reply. */
  steps?: PhoneStep[];
  /** Opens a group: the other side spoke last, or long enough ago to show the time again. */
  first: boolean;
};

/** How long a pause starts a new group under the same speaker. */
const GROUP_GAP_MS = 10 * 60_000;

const opensGroup = (item: Omit<ChatItem, 'first'>, last?: Omit<ChatItem, 'first'>) =>
  !last ||
  last.from !== item.from ||
  (item.at !== null &&
    last.at !== null &&
    Date.parse(item.at) - Date.parse(last.at) > GROUP_GAP_MS);

type Reply = PhoneDetail['replies'][number];

/** Codex appends private memory references after its answer. Leave examples and code alone. */
export function replySegments(reply: Reply) {
  const last = reply.segments.at(-1);
  if (reply.from !== 'agent' || !last || last.code) return reply.segments;
  const start = last.text.lastIndexOf('<oai-mem-citation>');
  if (start < 0 || (start && last.text[start - 1] !== '\n')) return reply.segments;
  const tail = last.text.slice(start).trimEnd();
  if (
    !/^<oai-mem-citation>\s*<citation_entries>/.test(tail) ||
    !(
      tail.endsWith('</oai-mem-citation>') ||
      (reply.streaming && !tail.includes('</oai-mem-citation>'))
    )
  )
    return reply.segments;
  const text = last.text.slice(0, start).trimEnd();
  const before = reply.segments.slice(0, -1);
  return text ? [...before, { code: false, text }] : before;
}

/** One gap's steps, oldest first, timed as the reply they led to (none while still working). */
type Run = { run: PhoneStep[]; at: string | null };

/**
 * Work can fall between prompts or commands. Without a message count, place a run by agent
 * replies alone, after the prompts that led to it in the oldest-first conversation.
 */
function withSteps(replies: Reply[], steps: PhoneStep[]): (Reply | Run)[] {
  const gap = (position: number, at: string | null, newer?: number) => {
    const run = steps
      .filter((step) =>
        step.newerMessages === undefined ? step.newer === newer : step.newerMessages === position,
      )
      .reverse();
    return run.length ? [{ run, at }] : [];
  };
  const out: (Reply | Run)[] = [...gap(0, null, 0)];
  let agent = 0;
  for (const [index, reply] of replies.entries()) {
    out.push(reply);
    const fromAgent = reply.from === 'agent';
    if (fromAgent) agent += 1;
    out.push(...gap(index + 1, reply.at, fromAgent ? agent : undefined));
  }
  return out;
}

/**
 * The conversation oldest first, so the newest sits at the bottom: the Mac's replies (sent newest
 * first) and the agent's steps among them (withSteps), then what this screen sent that the
 * transcript does not show yet, each marked where a group opens. A send the transcript already
 * holds (its text among the person's) is shown once.
 * ponytail: matched by text, so a second identical send hides once the first lands; match on
 * time if that ever matters.
 */
export function chatItems(
  replies: PhoneDetail['replies'],
  echoes: Outgoing[],
  steps: PhoneStep[] = [],
): ChatItem[] {
  // A queue hands over several messages as one, a blank line between them.
  const said = replies.filter((r) => r.from === 'you').map((r) => `\n\n${r.segments[0]?.text}\n\n`);
  const holds = (text: string) => said.some((each) => each.includes(`\n\n${text}\n\n`));
  const confirmed = new Set(replies.map((r) => r.sendId));
  const items: Omit<ChatItem, 'first'>[] = [
    ...withSteps(replies, steps)
      .reverse()
      .map((r) =>
        'run' in r
          ? // A run speaks for the agent, so it opens or joins the agent's group.
            {
              key: `steps:${r.run[0]?.id}`,
              from: 'agent' as const,
              at: r.at,
              segments: [],
              steps: r.run,
            }
          : {
              // Two replies with the same text share a revision, so the time tells them apart.
              key: `${r.from}:${r.id}:${r.at}`,
              from: r.from,
              at: r.at,
              segments: replySegments(r),
              footer: r.footer,
              streaming: r.streaming,
              commandOutput: r.commandOutput,
              ...(r.from === 'agent' ? { reply: r.id } : {}),
            },
      ),
    ...echoes
      .filter(
        (echo) => echo.sending || (echo.sendId ? !confirmed.has(echo.sendId) : !holds(echo.text)),
      )
      .map((echo) => ({
        key: `echo:${echo.key}`,
        from: 'you' as const,
        at: null,
        segments: [{ code: false, text: echo.photo ? `Photo. ${echo.text}` : echo.text }],
        sending: echo.sending,
      })),
  ];
  return items
    .filter(
      (item) =>
        item.from !== 'agent' ||
        item.steps ||
        item.segments.length ||
        item.footer ||
        item.commandOutput,
    )
    .map((item, index, shown) => ({ ...item, first: opensGroup(item, shown[index - 1]) }));
}

/** How many messages came after `seen`, the newest one shown when the person scrolled away. */
export function newSince(keys: string[], seen: string | undefined) {
  const at = seen === undefined ? -1 : keys.lastIndexOf(seen);
  return at < 0 ? 0 : keys.length - 1 - at;
}
