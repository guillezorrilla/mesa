import { AGENTS } from '../../agents/agents.js';
import type { TranscriptMessage } from '../../agents/transcripts.js';
import type { MesaContext } from '../../context.js';
import { clip } from '../../lib/clip.js';
import { redactWhole } from '../../lib/redact.js';
import type { SessionRecord } from '../../sessions/record/record.js';

// What a Vault capture's run reads on stdin (CONTEXT.md, Vault capture): which session it is,
// then the messages of its conversation newer than its last capture's mark (`through`).

// shortcut: 100,000 characters of a conversation, some 25k tokens, from its oldest new message, as a
// session settles its design early; the rest waits for the next capture, so a session that ends
// with more unread loses it. Chain captures at landing if that shows up.
/** How much of a session's conversation a vault-capture run about it is given. */
const CONVERSATION_CHARS = 100_000;

/**
 * A capture run's stdin, the time of the newest message in it, when its messages carry one, and
 * how many messages are newer than the mark, those left out of the budget too.
 */
export type CaptureInput = { text: string; upTo?: string; count: number };

/** When message `m` was written, epoch ms; none when its transcript gave no readable time. */
const timeOf = (m: TranscriptMessage) => {
  const at = m.at === undefined ? Number.NaN : Date.parse(m.at);
  return Number.isNaN(at) ? undefined : at;
};

/**
 * The messages in `about`'s native transcript written after `through` (all of them when there is
 * none), oldest first; none without a transcript on this machine. The transcript's tail is read
 * first, and the whole file when the tail starts after the mark: tool output fills a busy session's
 * file, and a 23 MiB one's 2 MiB tail held only its last 12 minutes, so its design went uncaptured.
 */
function newMessages(
  where: Pick<MesaContext, 'home' | 'env'>,
  about: SessionRecord,
  through: string | undefined,
) {
  if (about.agent === 'terminal' || !about.agentSessionId) return [];
  const transcripts = AGENTS[about.agent].transcripts;
  const file = transcripts?.file(where, about.agentSessionId);
  if (!transcripts || !file) return [];
  const mark = through === undefined ? undefined : Date.parse(through);
  const tail = transcripts.messages(file);
  const firstAt = tail.messages[0] && timeOf(tail.messages[0]);
  const reachesMark = mark !== undefined && firstAt !== undefined && firstAt <= mark;
  const { messages } =
    tail.truncated && !reachesMark ? transcripts.messages(file, Number.POSITIVE_INFINITY) : tail;
  if (mark === undefined) return messages;
  // A message with no time cannot be placed after a mark, so it is new only before the first one.
  return messages.filter((m) => (timeOf(m) ?? mark) > mark);
}

/**
 * What a vault-capture run about `about` reads on stdin: which session it is and its goal, then
 * its messages newer than `through`, each `[user] <text>` or `[assistant] <text>`, the oldest
 * that fit in CONVERSATION_CHARS, the oldest alone clipped to it (ending `...`) when it does not
 * fit whole, redacted as they leave Mesa; `upTo`, the newest time among them, is the mark it
 * leaves once it lands; `count` is every newer message. None when no message is newer, or no
 * transcript is on this machine.
 */
export function captureInput(
  deps: Pick<MesaContext, 'home' | 'env' | 'secrets'>,
  about: SessionRecord,
  through?: string,
): CaptureInput | undefined {
  const lines: string[] = [];
  let newest: number | undefined;
  let room = CONVERSATION_CHARS;
  const messages = newMessages(deps, about, through);
  for (const message of messages) {
    const line = `[${message.role}] ${message.text.trim()}`;
    const fits = line.length <= room;
    if (!fits && lines.length) break;
    lines.push(fits ? line : clip(line, room));
    const at = timeOf(message);
    if (at !== undefined && (newest === undefined || at > newest)) newest = at;
    if (!fits) break;
    room -= line.length + 1;
  }
  if (!lines.length) return undefined;
  const ended = about.endedAt ? `, ended ${about.endedAt}` : '';
  const head = [
    `Mesa session ${about.id} on ${about.project}, started ${about.startedAt}${ended}.`,
    ...(about.goal ? [`Its goal: ${about.goal}`] : []),
    `Its conversation${through ? ' since its last capture' : ''}, the oldest ${lines.length} of ${messages.length} messages:`,
  ];
  const text = redactWhole([...head, '', ...lines, ''].join('\n'), deps.home, deps.secrets());
  return {
    text,
    count: messages.length,
    ...(newest === undefined ? {} : { upTo: new Date(newest).toISOString() }),
  };
}
