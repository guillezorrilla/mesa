import { existsSync } from 'node:fs';
import { lastMatchingLine } from '../../lib/file-tail.js';
import { liveTail } from '../../lib/live-tail.js';
import { readTurns } from '../steps.js';
import {
  type Block,
  MESSAGE_TAIL,
  messageOf,
  named,
  parsedLine,
  promptsIn,
  type Transcripts,
} from '../transcripts.js';
import { codexHome, codexSessionIndex } from './paths.js';
import { codexHistory, rolloutForThread } from './rollouts.js';
import { codexStepEvents } from './steps.js';

// A Codex thread as a conversation: its rollout (rollouts.ts) read past the first line, and its
// name from the session index.

/** A thread's name: the `thread_name` of the last line for its id in the session index. */
function codexName(index: string, id: string): string | undefined {
  if (!existsSync(index)) return undefined;
  return (
    lastMatchingLine(index, (line) => {
      if (!line.includes(id)) return undefined;
      try {
        const entry = JSON.parse(line) as { id?: unknown; thread_name?: unknown };
        return entry.id === id ? (named(entry.thread_name) ?? '') : undefined;
      } catch {
        return undefined;
      }
    }) || undefined
  );
}

/** One rollout line, parsed: the fields its prompt and messages are read from. */
type Line = {
  type?: unknown;
  timestamp?: unknown;
  payload?: { type?: unknown; role?: unknown; content?: unknown };
};

/** The person's text in one rollout line, if it is theirs. */
function userText(line: Line): unknown[] {
  const payload = line.payload;
  if (line.type !== 'response_item' || payload?.type !== 'message' || payload.role !== 'user')
    return [];
  return Array.isArray(payload.content)
    ? payload.content.filter((b: Block) => b.type === 'input_text').map((b: Block) => b.text)
    : [];
}

/** The message a response item holds. */
function messageIn(line: string) {
  const entry = parsedLine<Line>(line);
  if (entry?.type !== 'response_item' || entry.payload?.type !== 'message') return undefined;
  return messageOf(entry.payload, entry.timestamp, line);
}

function isTurnContext(line: string) {
  if (!line.includes('turn_context')) return false;
  try {
    return (JSON.parse(line) as { type?: unknown }).type === 'turn_context';
  } catch {
    return false;
  }
}

/** What one line says to readTurns, parsed once and kept by liveTail. */
const turnLine = (line: string) => ({
  message: messageIn(line),
  events: codexStepEvents(line),
  turn: isTurnContext(line),
});

/** Codex's rollouts as its entry reads them (AGENTS, agents.ts). */
export const codexTranscriptReader: Transcripts<'codex'> = {
  history: codexHistory,
  file: rolloutForThread,
  name: (where, id) => codexName(codexSessionIndex(codexHome(where.home, where.env)), id),
  prompts: (file, count) => promptsIn(file, userText, count),
  messages: (file, bytes = MESSAGE_TAIL) => {
    const { values: lines, truncated } = liveTail(file, bytes, turnLine);
    // Codex's startup AGENTS and environment messages use role=user before turn_context.
    const firstTurn = lines.findIndex((line) => line.turn);
    const turns = readTurns(
      lines,
      ({ message }, index) =>
        message?.role === 'user' && (firstTurn < 0 || index < firstTurn) ? undefined : message,
      (line) => line.events,
    );
    return { ...turns, truncated };
  },
};
