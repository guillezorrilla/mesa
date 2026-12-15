import { z } from 'zod';
import type { ClickupLocationKind } from '../sources/clickup.js';

// A ClickUp ticket view as tickets.yaml keeps it (CONTEXT.md, Ticket view): the tasks of a List,
// of every List in a Folder or a Space, or of a saved ClickUp view, subtasks included, narrowed
// to the person's open tasks unless it says not.

const KINDS = ['list', 'folder', 'space', 'view'] as const satisfies readonly ClickupLocationKind[];
const ID = /^[\w-]+$/;

export const ClickupViewSchema = z.strictObject({
  name: z.string().trim().min(1).max(60),
  provider: z.literal('clickup'),
  /** The Workspace (ClickUp's team) it is in. */
  workspace: z.string().regex(ID),
  /** What it follows: a List, every List in a Folder or Space, or a saved ClickUp view. */
  kind: z.enum(KINDS),
  /** The List's, Folder's, Space's or view's id. */
  id: z.string().regex(ID, 'a ClickUp id is letters, digits, dashes and underscores'),
  /** Its name in ClickUp, and where it is (Space / Folder), kept to show them. */
  title: z.string().optional(),
  path: z.string().optional(),
  /** A saved view's type, such as board. */
  viewType: z.string().optional(),
  /** Every assignee's tasks, not only the person's. */
  everyone: z.boolean().optional(),
  /** Closed tasks too. */
  showDone: z.boolean().optional(),
});
export type ClickupView = z.infer<typeof ClickupViewSchema>;

/**
 * What `mesa tickets views add --provider clickup` takes: exactly one of a List, a Folder, a
 * Space or a saved view, each by its link or its id; a bare id is in `workspace`, else in the one
 * Workspace the connection reaches.
 */
export type ClickupViewInput = Pick<ClickupView, 'name' | 'everyone' | 'showDone'> & {
  provider: 'clickup';
  workspace?: string;
} & Partial<Record<ClickupLocationKind, string>>;
