import type { Gate } from './task-file.js';

/** A gate the Inbox shows: open, with its task's coordinator. */
export type OpenGate = Gate & { coordinator?: string };
