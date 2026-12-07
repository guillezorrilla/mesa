import type { PlacedStep } from '../agents/steps.js';
import type { TranscriptMessage } from '../agents/transcripts.js';
import { clip } from '../lib/clip.js';
import type { Evaluation } from './evaluate.js';
import type { NewDecision } from './log.js';
import { PACKET_CHARS } from './packet.js';
import type { SystemOneProvider } from './systemone.js';

// The evidence site at a turn's end: agents were told to ask it before calling work done, and in
// 770 sessions (2026-11-16 to 2026-12-07) 7 did. So Mesa asks it itself when a reply says the work
// is done, over what that turn ran, and continues the turn only when the model is sure the turn
// shows no evidence for it. Advice only: it never marks work done or undone.

// shortcut: English words a reply uses when it calls work done; a reply in another language is
// never checked. A model-read claim is the upgrade if replies slip past it.
const DONE =
  /\b(done|fixed|finished|completed?|implemented|resolved|passes|passing|merged|shipped)\b/i;

/** Whether `reply`, a turn's last message, says the work is done; a question does not. */
export const claimsDone = (reply: string) => DONE.test(reply) && !reply.trim().endsWith('?');

/** The claim the packet keeps (its 300 characters): the reply's end, where a turn says it is done. */
export const claimOf = (reply: string) => reply.trim().slice(-300);

/** How much of one tool's output the evidence keeps: its end, where results and errors print. */
const OUTPUT_TAIL = 400;
/** What the evidence packet spends before the evidence: the claim and its own words. */
const CLAIM_ROOM = 400;

/** One step as evidence: a tool call with its target, whether it failed and its output's end. */
function stepLine({ step }: PlacedStep): string | undefined {
  if (step.type === 'edit') return `edited ${step.path} (+${step.added} -${step.removed})`;
  if (step.type !== 'tool') return undefined;
  const failed = step.status === 'failed' ? ' (failed)' : '';
  const output = step.output.trim();
  const shown = output.length > OUTPUT_TAIL ? `...${output.slice(-OUTPUT_TAIL)}` : output;
  return `${step.name}: ${clip(step.target, 200)}${failed}${shown ? `\n${shown}` : ''}`;
}

/**
 * What the turn that just ended did, as evidence: each tool call and edit after the person's last
 * prompt, the newest that fit in a packet, oldest first; empty when the turn ran none.
 */
export function turnEvidence(turns: {
  messages: readonly TranscriptMessage[];
  steps: readonly PlacedStep[];
}): string {
  let prompt = -1;
  turns.messages.forEach((m, i) => {
    if (m.role === 'user' && !m.tool) prompt = i;
  });
  const lines = turns.steps
    .filter((placed) => placed.before > prompt)
    .map(stepLine)
    .filter((line): line is string => line !== undefined);
  const kept: string[] = [];
  let room = PACKET_CHARS - CLAIM_ROOM;
  for (let i = lines.length - 1; i >= 0; i--) {
    const line = lines[i] as string;
    if (line.length + 1 > room) break;
    kept.push(line);
    room -= line.length + 1;
  }
  return kept.reverse().join('\n');
}

/** Whether the model is sure the turn's evidence does not support its done claim. */
export const unsupported = (e: Evaluation) => e.status === 'accepted' && e.answer === false;

/** The probability the model gave that the evidence supports the claim, when it gave one. */
const supportedP = (e: Evaluation) =>
  typeof e.probabilities === 'number' ? e.probabilities : undefined;

/** What the turn is continued with when the model is sure the evidence is missing. */
export function doneAdvice(e: Evaluation): string {
  const p = supportedP(e);
  const how = [e.model, p === undefined ? '' : `p=${p.toFixed(2)} that it is shown`]
    .filter(Boolean)
    .join(', ');
  return [
    `Mesa decision advice (automatic; advice only, it never acts): the Decision model${how ? ` (${how})` : ''} does not see evidence in this turn that the work is done.`,
    'Before ending, run the check that shows it (the test, the command, the page) and show its output, or say plainly what is not verified yet.',
  ].join(' ');
}

/** The Decision log's line for one done check at a turn's end; the reply is never kept. */
export function doneEntry(
  e: Evaluation,
  session: { id: string; project: string },
  provider: SystemOneProvider,
  continued: boolean,
): NewDecision {
  const p = supportedP(e);
  return {
    site: 'evidence',
    session: session.id,
    project: session.project,
    question: 'Does this turn show the work it calls done?',
    rules: null,
    answer: typeof e.answer === 'boolean' ? (e.answer ? 'supported' : 'unsupported') : null,
    by: provider,
    status: e.status,
    changed: continued,
    ...(e.margin === undefined ? {} : { margin: e.margin }),
    ...(p === undefined ? {} : { probabilities: { supported: p, unsupported: 1 - p } }),
    ...(e.latencyMs ? { latencyMs: e.latencyMs } : {}),
  };
}
