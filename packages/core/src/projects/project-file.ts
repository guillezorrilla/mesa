import { z } from 'zod';
import { AgentSchema } from '../agents/agents.js';
import { PROJECT_TERMINAL_THEMES } from '../profile/terminal-palettes.js';
import {
  EDITOR_OVERRIDE_FIELDS,
  GIT_OVERRIDE_FIELDS,
  WORKTREE_OVERRIDE_FIELDS,
  withCarryRenamed,
} from './overrides.js';

export { slugify } from '../lib/slug.js';

/** A project's priority when its mesa.yaml gives none, or it cannot be read: the middle. */
export const DEFAULT_PRIORITY = 0.5;

const ProjectSchema = z.strictObject({
  name: z
    .string()
    .max(252, 'must fit projects/<name>.md: at most 252 ASCII characters')
    .regex(/^[a-z0-9]+(-[a-z0-9]+)*$/, 'must be a slug: lowercase letters, digits, and hyphens'),
  agent: AgentSchema.optional(),
  priority: z.number().min(0).max(1).default(DEFAULT_PRIORITY),
  guardrail: z.enum(['normal', 'strict']).default('normal'),
  // false keeps coordinators from allowing a worker's prompt here, whatever the profile says.
  coordinatorAllows: z.boolean().optional(),
  tmux: z.strictObject({ layout: z.string().optional() }).optional(),
  skills: z.array(z.string()).optional(),
  // Overrides of the profile's settings for this project; one left out is the profile's.
  worktrees: z
    .preprocess(withCarryRenamed, z.strictObject(WORKTREE_OVERRIDE_FIELDS).partial())
    .optional(),
  git: z.strictObject(GIT_OVERRIDE_FIELDS).partial().optional(),
  // No `custom`: its colors are each user's own, in their profile.
  terminal: z.strictObject({ theme: z.enum(PROJECT_TERMINAL_THEMES).optional() }).optional(),
  // Where a file of the project opens; the editor itself is each person's own.
  editor: z.strictObject(EDITOR_OVERRIDE_FIELDS).partial().optional(),
  /** Whether its sessions show the Logs panel's button (CONTEXT.md, Logs panel). */
  logs: z.strictObject({ panel: z.boolean().optional() }).optional(),
  // Whether its sessions may be shared, or only to the person's own store (CONTEXT.md, Share).
  sharing: z.union([z.boolean(), z.strictObject({ store: z.literal('own') })]).optional(),
  /**
   * The advisor of its new sessions, what that checks (both when it does not say), and the paths
   * one never signs off by itself (CONTEXT.md, Advisor).
   */
  advisor: z
    .strictObject({
      name: z.string().min(1).optional(),
      checks: z.array(z.enum(['plan', 'pull-request'])).optional(),
      human: z.array(z.string().min(1)).optional(),
    })
    .optional(),
  /** The shell command `mesa check` runs (CONTEXT.md, Check). */
  check: z.string().trim().min(1).optional(),
});

export type Project = z.infer<typeof ProjectSchema>;
