import type { Agent } from '../../agents/names.js';
import type { TranscriptStep } from '../../agents/steps.js';
import type { SavedReview } from '../input/reviews.js';

export type NativeResponse = {
  profile: string;
  session: string;
  agent: Agent;
  nativeSessionId: string;
  source: string;
  revision: string;
  text: string;
  /** Each fenced block's contents, for copying on its own (`replyBlocks`). */
  blocks: string[];
  at?: string;
  truncated: boolean;
};

/**
 * A prompt the person wrote among the responses: its text's revision, its text, when, and how many
 * of the responses are newer than it, which places it among them.
 */
export type NativePrompt = { revision: string; text: string; at?: string; newer: number };

/**
 * A slash command the person ran among the responses (transcript-commands), placed as a prompt is:
 * the command as typed and what it printed, `error` when to stderr; its transcript line's revision.
 */
export type NativeCommand = {
  revision: string;
  command: string;
  output?: string;
  error?: true;
  at?: string;
  newer: number;
};

/** A step the agent took among the responses (agents/steps.ts), placed as a prompt is. */
export type NativeStep = TranscriptStep & { newer: number };

export type SessionResponses = {
  rows: NativeResponse[];
  /** The person's prompts from the newest message back to the oldest response read, newest first. */
  prompts: NativePrompt[];
  /** The slash commands the person ran among them, newest first. */
  commands: NativeCommand[];
  /** What the agent did among the responses read, newest first. */
  steps: NativeStep[];
  /** The id of the step the agent is on now (currentStep), none when it is on none. */
  current?: string;
  reviews: SavedReview[];
  truncated: boolean;
  unavailable?: string;
};

export type ResponseReviewPreview = {
  id: string;
  target: string;
  source: string;
  revision: string;
  passage: string;
  comment: string;
  prompt: string;
};
