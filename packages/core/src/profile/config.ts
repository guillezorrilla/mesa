import { isAbsolute } from 'node:path';
import { z } from 'zod';
import { AgentSchema } from '../agents/agents.js';
import { LaunchDefaultsSchema } from '../agents/launch-flags.js';
import {
  type Agent,
  CLAUDE_MODEL,
  CLAUDE_PERMISSION_MODES,
  DEFAULT_AGENT,
} from '../agents/names.js';
import { DecisionsModelSchema } from '../decisions/types.js';
import { validExternalArgv } from '../files/external.js';
import { DEFAULT_COMMIT_RECIPE, DEFAULT_PULL_REQUEST_RECIPE } from '../git/recipes.js';
import { CloudViewSchema, GcpLogsSchema } from '../logs/gcp-config.js';
import { PHONE_PUSH_FIELDS } from '../phone/away.js';
import {
  EDITOR_OVERRIDE_FIELDS,
  GIT_OVERRIDE_FIELDS,
  WORKTREE_OVERRIDE_FIELDS,
  withCarryRenamed,
} from '../projects/overrides.js';
import { KEEP_AWAKE_MODES } from '../sessions/awake.js';
import { UPDATE_CHANNELS } from '../update/feeds.js';
import { PriceRatesSchema } from '../usage/pricing.js';
import {
  COLOR_VISION_MODES,
  DEFAULT_APPEARANCE,
  DEFAULT_TERMINAL_PREFERENCES,
  INTERFACE_DENSITIES,
  INTERFACE_FONTS,
  INTERFACE_THEMES,
  PROJECT_SORTS,
  SESSION_VIEWS,
  TERMINAL_APPS,
  WEB_LINK_TARGETS,
} from './preferences.js';
import {
  DEFAULT_SHORTCUTS,
  unbindTakenDefaults,
  uniqueShortcuts,
  validBinding,
} from './shortcuts.js';
import { TERMINAL_COLOR, TERMINAL_COLOR_KEYS, TERMINAL_THEMES } from './terminal-palettes.js';

/** The terminal apps `mesa attach --app` can open. */
export { TERMINAL_APPS } from './preferences.js';
export type TerminalApp = (typeof TERMINAL_APPS)[number];

/**
 * A file written before #488 may still have `decisions.backend` (only ever `rules`, or the adapter
 * ADR-0020 removed) or `decisions.adapter`: it loads, and the rules answer alone, as with the
 * default `model: none`. `decisions.model` took the backend's place.
 */
const withoutBackend = (decisions: unknown) => {
  if (!decisions || typeof decisions !== 'object') return decisions;
  const { adapter: _, backend: __, ...rest } = decisions as Record<string, unknown>;
  return rest;
};

/** Automatic decisions where the model is not proven yet: on unless the person turns them off. */
const DECISIONS_EXPERIMENTAL_DEFAULT = true;

// Strict objects, so a typo in `mesa config set` is an error, not a silent no-op; one in the file
// is dropped on load and named by `mesa doctor` (readConfig).
const ConfigShape = z.strictObject({
  vault: z.string().refine(isAbsolute, 'must be an absolute path'),
  // Vault capture (CONTEXT.md): on by default; `mesa config set vault.capture off` (CONFIG_ALIASES).
  vaultCapture: z
    .preprocess((v) => (v === 'on' ? true : v === 'off' ? false : v), z.boolean())
    .default(true),
  defaultAgent: AgentSchema.default(DEFAULT_AGENT),
  // The mesa skill teaches every agent Mesa starts to drive Mesa (skills/mesa), and mesa-vault
  // to read and save the profile vault's knowledge (skills/mesa-vault).
  skills: z.array(z.string()).default(['mesa', 'mesa-handoff', 'mesa-vault']),
  decisions: z
    .preprocess(
      withoutBackend,
      z.strictObject({
        // The hosted model asked when the rules are unsure; only one with a key in the Keychain
        // (`mesa decisions use`).
        model: DecisionsModelSchema.default('none'),
        threshold: z.number().min(0).max(1).default(0.7),
        // The person's opt-in to automatic decisions at the sites the model passed the quality
        // gate at but not yet the paired-workflow gate, marked experimental (ADR-0019, sites.ts).
        experimental: z.boolean().default(DECISIONS_EXPERIMENTAL_DEFAULT),
        // CLEF's Cloudflare account ID: not a secret, unlike its API token.
        cloudflareAccount: z.string().trim().min(1).optional(),
      }),
    )
    .prefault({}),
  sessions: z
    .strictObject({
      log: z.boolean().default(true),
      // Claude's status line in Mesa sessions ends with the session's estimated cost.
      statusLineCost: z.boolean().default(false),
      /** Forward PR events into their sessions (CONTEXT.md, PR event). */
      prEvents: z.boolean().default(true),
      /** Type a child session's reports into its parent (CONTEXT.md, Child report). */
      childReports: z.boolean().default(true),
      /** Seconds a child must stay idle before its `finished` report goes out; 0 is off (#1004). */
      reportHoldSeconds: z.number().int().nonnegative().default(120),
      /** A finished, unseen session sleeps after this many idle minutes; 0 is off (#897). */
      sleepAfterMinutes: z.number().int().nonnegative().default(0),
      /** A worker that reported done or failed sleeps after this many idle minutes; 0 is off. */
      workerSleepMinutes: z.number().int().nonnegative().default(5),
      // The agent-guidelines skill for every project, and the pointer line naming it.
      guidelines: z.boolean().default(true),
      /** When the app keeps the Mac from idle-sleeping (CONTEXT.md, Keep awake). */
      keepAwake: z.enum(KEEP_AWAKE_MODES).default('off'),
      coordinatorAllows: z.boolean().default(false),
      /** Tell a session whose turn ended on a usage limit to continue once it resets (CONTEXT.md, Limited session). */
      continueAfterLimit: z.boolean().default(false),
      /** What a bot's Home and the sessions it starts open in, whatever `terminal.sessionView` says. */
      botView: z.enum(['structured', 'terminal']).default('structured'),
      /** Name a session no one has named, by a cheap ask of its agent (or another available agent) over its first messages. */
      autoName: z.boolean().default(true),
    })
    .prefault({}),
  usage: z
    .strictObject({
      dailyAlertUsd: z.number().finite().nonnegative().default(0),
      weeklyAlertUsd: z.number().finite().nonnegative().default(0),
      monthlyAlertUsd: z.number().finite().nonnegative().default(0),
      /** The percent of a plan limit that raises its Inbox notice, once per window; 0 is off. */
      limitWarnAt: z.number().int().min(0).max(100).default(80),
      /** Plan limits (CONTEXT.md): `off` stops Antigravity's background `agy -p /usage` reads. */
      limits: z.strictObject({ antigravity: z.enum(['on', 'off']).default('on') }).prefault({}),
      /** ADR-0038: `off` stops every request Mesa makes to the provider for that agent's limits. */
      polling: z
        .strictObject({
          claude: z.enum(['on', 'off']).default('on'),
          codex: z.enum(['on', 'off']).default('on'),
        })
        .prefault({}),
      /** List prices by model id, for a model Mesa has none for or one whose price changed. */
      prices: z.record(z.string(), PriceRatesSchema).default({}),
    })
    .prefault({}),
  notifications: z
    .strictObject({
      quiet: z.boolean().default(false),
      // The Dock badge and the sidebar's dot while sessions wait for input.
      visualAlert: z.boolean().default(true),
      inputRequired: z.enum(['off', 'silent', 'sound']).default('sound'),
      finished: z.enum(['off', 'silent', 'sound']).default('sound'),
      subagent: z.enum(['off', 'silent', 'sound']).default('silent'),
      doctor: z.enum(['off', 'silent', 'sound']).default('silent'),
      automation: z.enum(['off', 'silent', 'sound']).default('silent'),
    })
    .prefault({}),
  /** When the paired phone gets a push for a session that needs you or finished (#1016). */
  phone: z
    .strictObject({
      push: PHONE_PUSH_FIELDS.push.default('away'),
      awayAfter: PHONE_PUSH_FIELDS.awayAfter.default(5),
      finished: PHONE_PUSH_FIELDS.finished.default(true),
    })
    .prefault({}),
  /** Whether sessions of this profile may be shared, and where (CONTEXT.md, Share and Share store). */
  sharing: z
    .strictObject({
      enabled: z.boolean().default(true),
      store: z.enum(['mesa', 'own']).default('mesa'),
      // Where the person's own store is; the Rust schema checks its words.
      bucket: z
        .strictObject({
          kind: z.enum(['s3', 'gcs']),
          endpoint: z.string(),
          bucket: z.string(),
          region: z.string(),
          prefix: z.string(),
          /** What its guided setup chose; one typed in by hand has none. */
          made: z
            .strictObject({ place: z.string(), days: z.number().optional(), key: z.string() })
            .optional(),
        })
        .optional(),
    })
    .prefault({}),
  application: z
    .strictObject({
      warnBeforeQuit: z.boolean().default(true),
      backupOnClose: z.boolean().default(false),
    })
    .prefault({}),
  onboarding: z
    .strictObject({
      status: z.enum(['active', 'complete']).default('complete'),
      step: z.number().int().min(0).max(3).default(0),
      // First-run discovery (CONTEXT.md): offered at launch while pending with no projects, or started.
      discovery: z.enum(['pending', 'started', 'complete', 'dismissed']).default('pending'),
      // The workspace tip that offers a Decision model, until it is closed or a model is chosen.
      decisionTip: z.enum(['pending', 'dismissed']).default('pending'),
      // The one-time dialog that offers the iPhone beta, until it is closed; a paired phone hides it.
      phoneBeta: z.enum(['pending', 'dismissed']).default('pending'),
      // The one-time welcome of the bots tour, until it is taken or closed.
      botsTour: z.enum(['pending', 'dismissed']).default('pending'),
      // The one-time offer of Chat to a person who keeps opening sessions in Terminal.
      chatTip: z.enum(['pending', 'dismissed']).default('pending'),
      // The one-time offer to ask bots from Slack.
      slackTip: z.enum(['pending', 'dismissed']).default('pending'),
    })
    .prefault({}),
  appearance: z
    .strictObject({
      theme: z.enum(INTERFACE_THEMES).default(DEFAULT_APPEARANCE.theme),
      font: z.enum(INTERFACE_FONTS).default(DEFAULT_APPEARANCE.font),
      fontSize: z.number().int().min(12).max(20).default(DEFAULT_APPEARANCE.fontSize),
      diffFontSize: z.number().int().min(10).max(20).default(DEFAULT_APPEARANCE.diffFontSize),
      fileTreeFontSize: z
        .number()
        .int()
        .min(10)
        .max(20)
        .default(DEFAULT_APPEARANCE.fileTreeFontSize),
      density: z.enum(INTERFACE_DENSITIES).default(DEFAULT_APPEARANCE.density),
      colorVision: z.enum(COLOR_VISION_MODES).default(DEFAULT_APPEARANCE.colorVision),
      /** The status bar of plan limit chips along the window's bottom edge (#1315). */
      statusBar: z.boolean().default(true),
      /** Detailed: every window with its bar; Compact: one per agent (the app's standingLimit). */
      statusBarLayout: z.enum(['detailed', 'compact']).default('compact'),
      /** Whether a plan limit's percent counts what is used or what is left. */
      statusBarPercent: z.enum(['used', 'remaining']).default('used'),
      /** The agents whose chip is hidden; a hidden Antigravity is not read in the background. */
      statusBarHidden: z.array(AgentSchema).default([]),
    })
    .prefault({}),
  terminal: z
    .strictObject({
      app: z.enum(TERMINAL_APPS).default('Terminal'),
      theme: z.enum(TERMINAL_THEMES).default(DEFAULT_TERMINAL_PREFERENCES.theme),
      fontSize: z.number().int().min(10).max(24).default(DEFAULT_TERMINAL_PREFERENCES.fontSize),
      fontFamily: z
        .string()
        .trim()
        .min(1)
        .max(200)
        .default(DEFAULT_TERMINAL_PREFERENCES.fontFamily),
      optionAsMeta: z.boolean().default(DEFAULT_TERMINAL_PREFERENCES.optionAsMeta),
      naturalSelection: z.boolean().default(DEFAULT_TERMINAL_PREFERENCES.naturalSelection),
      scrollSpeed: z
        .number()
        .int()
        .min(1)
        .max(20)
        .default(DEFAULT_TERMINAL_PREFERENCES.scrollSpeed),
      extraSubmitKey: z
        .enum(['none', 'cmd-enter'])
        .default(DEFAULT_TERMINAL_PREFERENCES.extraSubmitKey),
      newlineKey: z
        .enum(['native', 'shift-enter'])
        .default(DEFAULT_TERMINAL_PREFERENCES.newlineKey),
      wezTermNewTab: z.boolean().default(DEFAULT_TERMINAL_PREFERENCES.wezTermNewTab),
      // Copy over a session terminal on hover, for the agent's latest reply.
      messageActions: z.boolean().default(DEFAULT_TERMINAL_PREFERENCES.messageActions),
      // How a session with no choice of its own opens: Terminal, or Chat over its transcript.
      sessionView: z.enum(SESSION_VIEWS).default(DEFAULT_TERMINAL_PREFERENCES.sessionView),
      // Where a web link clicked in a session terminal opens.
      webLinks: z.enum(WEB_LINK_TARGETS).default(DEFAULT_TERMINAL_PREFERENCES.webLinks),
      // The `custom` palette (terminal-palettes.ts), which needs all 20.
      colors: z
        .strictObject(
          Object.fromEntries(
            TERMINAL_COLOR_KEYS.map((key) => [
              key,
              z.string().regex(TERMINAL_COLOR, 'must be a #rrggbb color').optional(),
            ]),
          ) as Record<(typeof TERMINAL_COLOR_KEYS)[number], z.ZodOptional<z.ZodString>>,
        )
        .optional(),
    })
    .refine(
      ({ theme, colors }) =>
        theme !== 'custom' || TERMINAL_COLOR_KEYS.every((key) => colors?.[key]),
      {
        path: ['colors'],
        message: `the custom theme needs all ${TERMINAL_COLOR_KEYS.length} colors`,
      },
    )
    .prefault({}),
  editor: z
    .strictObject({
      openIn: EDITOR_OVERRIDE_FIELDS.openIn.default('mesa'),
      autosave: z.boolean().default(true),
      // Unset, the editor's font is the terminal's.
      fontFamily: z.string().trim().min(1).max(200).optional(),
      fontSize: z.number().int().min(10).max(24).default(13),
      tabSize: z.number().int().min(2).max(8).default(2),
      wordWrap: z.boolean().default(true),
      // How a Markdown file opens.
      markdown: z.enum(['rendered', 'source']).default('rendered'),
      vim: z.boolean().default(false),
      external: z
        .array(z.string().min(1))
        .max(16)
        .refine(
          (argv) => !argv.length || validExternalArgv(argv),
          'must be an absolute executable argv with one {file} argument',
        )
        .default([]),
    })
    .refine(({ openIn, external }) => openIn !== 'external' || external.length > 0, {
      path: ['openIn'],
      message: 'external needs an editor: set editor.external first',
    })
    .prefault({}),
  worktrees: z
    .preprocess(
      withCarryRenamed,
      z
        .strictObject({
          location: z.enum(['profile', 'sibling', 'nested', 'custom']).default('profile'),
          customRoot: z.string().refine(isAbsolute, 'must be an absolute path').optional(),
          base: WORKTREE_OVERRIDE_FIELDS.base.optional(),
          fetch: WORKTREE_OVERRIDE_FIELDS.fetch.default(false),
          sparseDirectories: WORKTREE_OVERRIDE_FIELDS.sparseDirectories.default([]),
          carry: WORKTREE_OVERRIDE_FIELDS.carry.default([]),
          setup: WORKTREE_OVERRIDE_FIELDS.setup.default([]),
          // A new session's setup blocks its start, or runs in a window beside its agent (#901).
          setupWhile: z.enum(['block', 'parallel']).default('block'),
          teardown: WORKTREE_OVERRIDE_FIELDS.teardown.default([]),
          // Pre-checks "also delete branch" when the app removes a session's worktree.
          deleteBranch: z.boolean().default(false),
          cleanupAfterDays: WORKTREE_OVERRIDE_FIELDS.cleanupAfterDays.default(0),
        })
        .refine(
          (settings) => settings.location !== 'custom' || settings.customRoot,
          'customRoot is required for custom location',
        ),
    )
    .prefault({}),
  shortcuts: z
    .preprocess(
      unbindTakenDefaults,
      z
        .strictObject(
          Object.fromEntries(
            Object.entries(DEFAULT_SHORTCUTS).map(([action, key]) => [
              action,
              z
                .string()
                .refine(
                  (value) => validBinding(action, value),
                  'must be Mod plus a letter or digit, or empty',
                )
                .default(key),
            ]),
          ) as Record<keyof typeof DEFAULT_SHORTCUTS, z.ZodDefault<z.ZodString>>,
        )
        .refine(uniqueShortcuts, 'shortcuts must be unique'),
    )
    .prefault({}),
  sidebar: z
    .strictObject({
      // Retired with the sidebar's tab bar (#1579): accepted and ignored (ADR-0013's deprecation).
      tabs: z.array(z.strictObject({ id: z.string(), shown: z.boolean() })).optional(),
      tabStyle: z.enum(['labels', 'compact', 'icons']).default('compact'),
      /** The sidebar's bots in a group for each project. */
      botsByProject: z.boolean().default(false),
    })
    .prefault({}),
  // The sidebar's project order, and `mesa projects` without --sort.
  projects: z.strictObject({ sort: z.enum(PROJECT_SORTS).default('name') }).prefault({}),
  grid: z
    .strictObject({
      groups: z
        .array(
          z.strictObject({
            name: z.string().trim().min(1).max(60),
            project: z.string().optional(),
            sessions: z.array(z.string().regex(/^[0-9a-z]{8}$/)).min(1),
          }),
        )
        .refine(
          (groups) =>
            new Set(groups.map((group) => group.name.toLowerCase())).size === groups.length,
          'grid group names must be unique',
        )
        .default([]),
    })
    .prefault({}),
  /** How a headless run may act (mesa run): claude's --permission-mode and --allowedTools. */
  run: z
    .strictObject({
      permissionMode: z.enum(CLAUDE_PERMISSION_MODES).default('acceptEdits'),
      allowedTools: z.array(z.string().min(1)).default([]),
    })
    .prefault({}),
  /** Each agent's native launch flags on new and resumed sessions; unset uses its native config. */
  agents: LaunchDefaultsSchema,
  /** The recipes `git-text` runs follow; a project's mesa.yaml overrides each (git/recipes.ts). */
  git: z
    .strictObject({
      commitMessageRecipe: GIT_OVERRIDE_FIELDS.commitMessageRecipe.default(DEFAULT_COMMIT_RECIPE),
      pullRequestRecipe: GIT_OVERRIDE_FIELDS.pullRequestRecipe.default(DEFAULT_PULL_REQUEST_RECIPE),
    })
    .prefault({}),
  logs: z
    .strictObject({
      /** Whether a session with a project shows the Logs panel's button; a project's mesa.yaml overrides it. */
      panel: z.boolean().default(true),
      /** Retired: Logs is always in the sidebar. Accepted and ignored. */
      cloudTab: z.boolean().default(true),
      /** Where Cloud Logs reads; unset, Logs shows its setup. */
      gcp: GcpLogsSchema.optional(),
      views: z.array(CloudViewSchema).default([]),
      /** The GCP projects whose prod entries a person let Ask send to the model (logs/ask.ts). */
      prodAsk: z.array(z.string()).default([]),
      /** Whether emails and IP addresses are masked in what Ask sends to the model (logs/mask.ts). */
      mask: z.boolean().default(true),
      /**
       * The registered project each service's Fix in session starts in, and whose code Ask reads,
       * by `<project>/<name>`.
       */
      fixProjects: z.record(z.string(), z.string()).default({}),
      /** The model Ask's run answers with (logs/ask.ts): a capable one, as it reads code and a range. */
      askModel: CLAUDE_MODEL.default('claude-opus-5-5'),
      /** The GCP projects Cloud Logs read last, newest first (the project switcher's Recent). */
      recentProjects: z.array(z.string()).default([]),
      /** The GCP projects starred in the project switcher. */
      starredProjects: z.array(z.string()).default([]),
    })
    .prefault({}),
  /** Which releases Mesa updates to (ADR-0018); unset follows the running version's channel. */
  update: z.strictObject({ channel: z.enum(UPDATE_CHANNELS).optional() }).prefault({}),
  /** Name to a literal value or an `env:VAR` reference. Never printed in the clear. */
  keys: z.record(z.string(), z.string()).default({}),
});

/** The keys only the Managed config has (CONTEXT.md); of a secret, only that it is there. */
type ManagedOnly = {
  org?: { id?: string; name?: string; person?: string };
  agents?: { allowed?: Agent[] };
  sources?: { allowed?: string[] };
  sharing?: { audience?: 'company'; companyKeys?: number };
  [section: string]: unknown;
};

/** `mesa config --json`: the settings, and with a Managed config the keys the company decides. */
export type Config = z.infer<typeof ConfigShape> & {
  managed?: string[];
  managedOnly?: ManagedOnly;
};
