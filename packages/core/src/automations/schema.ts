import { z } from 'zod';
import { AGENT_NAMES } from '../agents/names.js';
import { AGENT_STATES } from '../agents/states.js';
import { relativeFilePath } from '../git/path.js';
import { GENERAL_PROJECT } from '../sessions/record/general.js';
import { SESSION_ID_PATTERN } from '../sessions/record/id.js';
import { cronFields } from './cron.js';
import { MONITOR_CHANNEL, MONITOR_NAME, MONITOR_SERVER, monitorSources } from './monitor.js';

const text = z.string().trim().min(1);
const TRIGGER_FIELDS = {
  cron: ['cron'],
  file: ['file'],
  state: ['state'],
  pr: ['pr', 'again', 'author', 'label', 'into'],
  ticket: ['view', 'savedView', 'changes'],
  // A bot asked on a ticket or a pull request: a run's rule, never one of the person's.
  asked: [],
  // What a bot waits for once, which is never one of theirs either.
  once: [],
} as const;
const REQUIRED_TRIGGER = {
  cron: ['cron'],
  file: ['file'],
  state: ['state'],
  pr: ['pr'],
  ticket: [],
  asked: [],
  once: [],
} as const;
/** The pull request events a `when: pr` rule can start on. */
export const PR_EVENTS = [
  'opened',
  'check-failed',
  'checks-passed',
  'review-asked',
  'review',
  'comment',
  'conflicted',
  'merged',
  'released',
] as const;
const ACTION_FIELDS = {
  skill: ['skill', 'args', 'agent'],
  send: ['session', 'prompt'],
  open: ['goal', 'agent'],
  refresh: ['notes', 'agent'],
  ask: ['bot', 'prompt', 'preset', 'monitor'],
} as const;
const REQUIRED_ACTION = {
  skill: ['skill'],
  send: ['session', 'prompt'],
  open: ['goal'],
  refresh: [],
  ask: ['bot'],
} as const;

const sourceFields = {
  source: z
    .string()
    .regex(MONITOR_NAME)
    .refine(
      (name) => name === name.trim() && (name.toLowerCase() !== 'webhook' || name === 'Webhook'),
    ),
  scope: text.max(500).optional(),
  check: z.literal('status').optional(),
  server: z.string().regex(MONITOR_SERVER).optional(),
  channel: z.string().regex(MONITOR_CHANNEL).optional(),
};
const response = z.enum(['report', 'investigate', 'ticket', 'pr']);

/** Profile-local rules. Trigger and action details exist only for the selected kinds. */
export const AutomationRuleSchema = z
  .strictObject({
    name: text.max(80),
    project: text,
    enabled: z.boolean().default(true),
    when: z.enum(['cron', 'file', 'state', 'pr', 'ticket', 'asked', 'once']),
    cron: text.optional(),
    file: text
      .refine((path) => {
        try {
          relativeFilePath(path);
          return !path.includes('\\');
        } catch {
          return false;
        }
      }, 'file must be a project-relative path without ..')
      .optional(),
    state: z.enum(AGENT_STATES).optional(),
    pr: z.enum(PR_EVENTS).optional(),
    // Hours after a merge or a release at which the rule looks at it again: 2,8,24.
    again: z
      .string()
      .regex(/^\d{1,2}(,\d{1,2}){0,5}$/)
      .optional(),
    // The pull requests it is limited to: who opened it, a label on it and its target branch.
    author: text.max(255).optional(),
    label: text.max(255).optional(),
    into: text.max(255).optional(),
    // One followed ticket view by name; none watches every view the project follows.
    view: text.max(60).optional(),
    savedView: text.max(60).optional(),
    changes: text.max(200).optional(),
    run: z.enum(['skill', 'send', 'open', 'refresh', 'ask']),
    // The bot a `run: ask` rule asks, in its Home chat.
    bot: text.max(40).optional(),
    skill: text.optional(),
    args: z.array(z.string()).optional(),
    session: z.string().regex(SESSION_ID_PATTERN).optional(),
    prompt: z.string().min(1).max(20_000).optional(),
    monitor: z
      .union([
        z.strictObject({ ...sourceFields, response }),
        z.strictObject({ sources: z.array(z.strictObject(sourceFields)).min(1), response }),
      ])
      .optional(),
    // A bot's Heartbeat or check-in, whose prompt is built from its goals when one is due.
    preset: z.enum(['heartbeat', 'daily', 'weekly', 'monthly']).optional(),
    goal: z.string().min(1).max(20_000).optional(),
    notes: z.boolean().optional(),
    agent: z.enum(AGENT_NAMES).optional(),
    guardrail: z.enum(['ask', 'allow']),
  })
  .superRefine((rule, ctx) => {
    const allowed: readonly string[] = [...TRIGGER_FIELDS[rule.when], ...ACTION_FIELDS[rule.run]];
    const details = [
      ...new Set([...Object.values(TRIGGER_FIELDS).flat(), ...Object.values(ACTION_FIELDS).flat()]),
    ];
    for (const key of details) {
      if (rule[key] !== undefined && !allowed.includes(key))
        ctx.addIssue({
          code: 'custom',
          path: [key],
          message: `${key} does not apply to this trigger/action`,
        });
    }
    for (const key of [...REQUIRED_TRIGGER[rule.when], ...REQUIRED_ACTION[rule.run]]) {
      if (rule[key] === undefined)
        ctx.addIssue({ code: 'custom', path: [key], message: `${key} is required` });
    }
    if (rule.again && rule.pr !== 'merged' && rule.pr !== 'released')
      ctx.addIssue({
        code: 'custom',
        path: ['again'],
        message: 'again goes with pr: merged or released',
      });
    for (const key of ['author', 'label', 'into'] as const)
      if (rule.pr === 'released' && rule[key])
        ctx.addIssue({
          code: 'custom',
          path: [key],
          message: `${key} goes with a pull request, which a release or tag is not`,
        });
    if (rule.savedView && rule.view)
      ctx.addIssue({
        code: 'custom',
        path: ['savedView'],
        message: 'choose either a saved view or a followed view',
      });
    if (rule.run !== 'ask' && (rule.savedView || rule.changes))
      ctx.addIssue({
        code: 'custom',
        path: ['run'],
        message: 'saved views and change checks are for bots',
      });
    if (rule.run === 'ask' && (rule.prompt === undefined) === (rule.preset === undefined))
      ctx.addIssue({ code: 'custom', path: ['prompt'], message: 'prompt is required' });
    if (rule.monitor && (!['cron', 'file'].includes(rule.when) || !rule.prompt?.trim()))
      ctx.addIssue({
        code: 'custom',
        path: ['monitor'],
        message: 'A monitor needs a schedule or event file and something to watch',
      });
    if (rule.monitor?.response === 'pr' && rule.project === GENERAL_PROJECT)
      ctx.addIssue({
        code: 'custom',
        path: ['project'],
        message: 'Choose a project for a draft PR',
      });
    if (
      rule.monitor &&
      rule.when !== 'file' &&
      monitorSources(rule.monitor).some((row) => row.source === 'Webhook')
    )
      ctx.addIssue({
        code: 'custom',
        path: ['monitor'],
        message: 'A webhook needs a local relay file',
      });
    for (const key of ['cron', 'changes'] as const) {
      const schedule = rule[key];
      if (!schedule) continue;
      try {
        cronFields(schedule);
      } catch {
        ctx.addIssue({
          code: 'custom',
          path: [key],
          message: 'invalid five-field numeric cron',
        });
      }
    }
  });

export type AutomationRule = z.infer<typeof AutomationRuleSchema>;

/** What `mesa automations pulls` says of a project's open pull requests, for the limits of a rule. */
export type OpenPulls = {
  provider: 'github' | 'bitbucket' | null;
  /** `ready` when they were read. */
  state: string;
  hasLabels?: boolean;
  /** How many there are, and how many are within the limits asked about. */
  open?: number;
  matches?: number;
  /** There are more than one read lists. */
  more?: boolean;
  authors?: string[];
  labels?: string[];
  targets?: string[];
};

/** Read-only projection. Never write counters back to a rule. */
export type ListedAutomation = AutomationRule & {
  monitorStats?: {
    method: 'agent' | 'status' | 'mixed';
    maxTurnsPerDay: number;
    lastCheck?: string;
    reason?: string;
    sourceChecks: number;
    skippedCalls: number;
    dispatchedTurns: number;
    manualTurns: number;
    unavailableChecks: number;
    sources: {
      source: string;
      scope: string | null;
      method: 'agent' | 'status';
      account?: string;
      at?: string | null;
      result?: string | null;
      reason?: string | null;
    }[];
  };
};
