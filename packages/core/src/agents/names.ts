import { z } from 'zod';
// The agents Mesa runs, by name and as a person reads each. Pure, so the app bundles it
// (@mesa/core/browser) for its New session dialog; what each one runs and reads is AGENTS
// (agents.ts).

export const AGENT_LABELS = {
  claude: 'Claude Code',
  codex: 'Codex',
  antigravity: 'Antigravity CLI',
} as const;

export type Agent = keyof typeof AGENT_LABELS;
export const AGENT_NAMES = Object.keys(AGENT_LABELS) as [Agent, ...Agent[]];
export const DEFAULT_AGENT: Agent = 'claude';
/** `agent`'s label, or its name for one this build does not know (a newer Mac's, on the phone). */
export const agentLabel = (agent: string): string => AGENT_LABELS[agent as Agent] ?? agent;
export const AGENT_EXECUTABLES = { claude: 'claude', codex: 'codex', antigravity: 'agy' } as const;

/** Qualified native operations. Mesa-owned stop, queue, handoff, and worktree controls apply to all. */
export const AGENT_CAPABILITIES = {
  claude: {
    verifiedVersion: '2.1.358',
    interactive: true,
    headless: true,
    nativeId: true,
    resume: true,
    plan: true,
    goal: true,
    background: true,
    fork: true,
    adopt: true,
    history: true,
    search: true,
    context: true,
    addDir: true,
    /** Its turns report back to a parent (CONTEXT.md, Child report), so it can be a Worker. */
    worker: true,
    nativeState: 'hook-and-listing',
  },
  codex: {
    verifiedVersion: '0.180.0',
    interactive: true,
    headless: true,
    nativeId: true,
    resume: true,
    plan: false,
    goal: true,
    background: false,
    fork: true,
    adopt: true,
    history: true,
    search: true,
    context: true,
    addDir: true,
    worker: true,
    nativeState: 'hook-or-screen',
  },
  antigravity: {
    verifiedVersion: '1.6.7',
    interactive: true,
    headless: true,
    nativeId: true,
    resume: true,
    plan: true,
    goal: true,
    background: false,
    fork: true,
    adopt: false,
    history: false,
    search: false,
    context: true,
    addDir: true,
    worker: true,
    nativeState: 'hook-or-screen',
  },
} as const;

export type AgentCapability = Exclude<
  keyof (typeof AGENT_CAPABILITIES)['claude'],
  'nativeState' | 'verifiedVersion'
>;
export const supportsAgentCapability = (agent: Agent, capability: AgentCapability): boolean =>
  AGENT_CAPABILITIES[agent][capability];
export const supportsPlanStart = (agent: Agent) => supportsAgentCapability(agent, 'plan');

type AgentCapabilityResult = (typeof AGENT_CAPABILITIES)[Agent] & {
  installed: boolean;
  version?: string;
  matchesVerifiedVersion: boolean;
};

/** Join Doctor's live probe to the version on which each native operation was qualified. */
export function agentCapabilityReport(
  checks: readonly { name: string; ok: boolean; version?: string }[],
) {
  return Object.fromEntries(
    AGENT_NAMES.map((agent) => {
      const capability = AGENT_CAPABILITIES[agent];
      const check = checks.find((row) => row.name === AGENT_EXECUTABLES[agent]);
      return [
        agent,
        {
          ...capability,
          installed: check?.ok === true,
          ...(check?.version ? { version: check.version } : {}),
          matchesVerifiedVersion:
            check?.ok === true && check.version === capability.verifiedVersion,
        },
      ];
    }),
  ) as Record<Agent, AgentCapabilityResult>;
}

/** What a bot can have on an agent. */
type AgentBots = {
  /** To only read: why the installed one cannot, and what the person should know where it can. */
  read: { chatOnly: boolean; note?: string; why?: string };
  /** To start without an app. */
  appsOff: { chatOnly: boolean };
};

/** What `mesa agents --json` gives: per agent, installed, its version, its qualified operations, and what a bot can have on it. */
export type AgentCapabilityReport = Record<Agent, AgentCapabilityResult & { bots: AgentBots }>;

/** The permission modes `claude -p --permission-mode` takes (Claude Code 2.1.283). */
export const CLAUDE_PERMISSION_MODES = [
  'acceptEdits',
  'auto',
  'bypassPermissions',
  'manual',
  'dontAsk',
  'plan',
] as const;

/** A model as a person reads it: `claude-sonnet-5-5` as Sonnet 5.5, any other name as it is. */
export function modelLabel(model: string) {
  const [, name = '', major, minor] = /^claude-([a-z]+)-(\d+)-(\d+)/.exec(model) ?? [];
  return name ? `${name[0]?.toUpperCase()}${name.slice(1)} ${major}.${minor}` : model;
}

/** The approval policies `codex --ask-for-approval` takes (Codex 0.159.2). */
export const CODEX_APPROVAL_POLICIES = ['on-request', 'never'] as const;
/** The sandbox policies `codex --sandbox` takes (Codex 0.159.2). */
export const CODEX_SANDBOXES = ['read-only', 'workspace-write', 'danger-full-access'] as const;
/** Antigravity CLI's modes (1.6.2); `auto` is its own default, and `default` asks each time. */
export const ANTIGRAVITY_MODES = ['auto', 'default', 'accept-edits', 'plan'] as const;

/** A Claude model one of Mesa's own runs may take (logs.askModel): an alias or a model id, one shell-safe word. */
export const CLAUDE_MODEL = z
  .string()
  .regex(
    /^(?:opus|sonnet|haiku|claude-[a-z0-9-]+)$/,
    'a Claude model: opus, sonnet, haiku or claude-<id>',
  );
