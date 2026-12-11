import { existsSync } from 'node:fs';
import { isAbsolute } from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { parse } from 'yaml';
import { z } from 'zod';
import { AgentSchema } from '../agents/agents.js';
import { LaunchDefaultsSchema } from '../agents/launch-flags.js';
import { CLAUDE_MODEL, CLAUDE_PERMISSION_MODES, DEFAULT_AGENT } from '../agents/names.js';
import { DecisionsModelSchema } from '../decisions/types.js';
import { validExternalArgv } from '../files/external.js';
import { DEFAULT_COMMIT_RECIPE, DEFAULT_PULL_REQUEST_RECIPE } from '../git/recipes.js';
import type { LockDeps } from '../lib/lock-file.js';
import type { Env } from '../lib/process.js';
import { REDACTED } from '../lib/redact.js';
import { MesaError } from '../lib/result.js';
import { parseWith } from '../lib/schema.js';
import { readKnownYaml, setYamlPath, valueAt } from '../lib/yaml-file.js';
import { CloudViewSchema, GcpLogsSchema } from '../logs/gcp-config.js';
import { PHONE_PUSH_FIELDS } from '../phone/away.js';
import {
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
import { DEFAULT_SHORTCUTS, unbindTakenDefaults, validBinding } from './shortcuts.js';
import { SidebarSettingsSchema } from './sidebar-tabs.js';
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

/**
 * Top-level sections Mesa no longer reads, each with the reason `mesa config set` gives. A file
 * written before one was removed still loads, and the section is ignored.
 */
const REMOVED_KEYS: Record<string, string> = {
  board: 'board settings were removed with the Board view',
};

/**
 * Dotted paths `mesa config set` takes for a field stored under another name: `vault` is the
 * vault's path, so its capture switch sits beside it as `vaultCapture`.
 */
const CONFIG_ALIASES: Record<string, string> = {
  'vault.capture': 'vaultCapture',
  // The name `worktrees.carry` had before it took files (withCarryRenamed).
  'worktrees.carryIgnoredDirectories': 'worktrees.carry',
};

const WithoutRemovedKeys = z
  .unknown()
  .transform((config) =>
    config && typeof config === 'object'
      ? Object.fromEntries(Object.entries(config).filter(([key]) => !(key in REMOVED_KEYS)))
      : config,
  );

/** Automatic decisions where the model is not proven yet: on unless the person turns them off. */
export const DECISIONS_EXPERIMENTAL_DEFAULT = true;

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
      prEvents: z.boolean().default(false),
      /** Type a child session's reports into its parent (CONTEXT.md, Child report). */
      childReports: z.boolean().default(true),
      /** Seconds a child must stay idle before its `finished` report goes out; 0 is off (#1004). */
      reportHoldSeconds: z.number().int().nonnegative().default(120),
      /** A finished, unseen session sleeps after this many idle minutes; 0 is off (#897). */
      sleepAfterMinutes: z.number().int().nonnegative().default(0),
      // The agent-guidelines skill for every project, and the pointer line naming it.
      guidelines: z.boolean().default(true),
      /** When the app keeps the Mac from idle-sleeping (CONTEXT.md, Keep awake). */
      keepAwake: z.enum(KEEP_AWAKE_MODES).default('off'),
    })
    .prefault({}),
  usage: z
    .strictObject({
      dailyAlertUsd: z.number().finite().nonnegative().default(0),
      weeklyAlertUsd: z.number().finite().nonnegative().default(0),
      monthlyAlertUsd: z.number().finite().nonnegative().default(0),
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
      // Copy and Replies over a session terminal on hover, for the agent's latest reply.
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
      fontSize: z.number().int().min(10).max(24).default(13),
      tabSize: z.number().int().min(2).max(8).default(2),
      wordWrap: z.boolean().default(false),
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
                .refine(validBinding, 'must be Mod plus a letter or digit, or empty')
                .default(key),
            ]),
          ) as Record<keyof typeof DEFAULT_SHORTCUTS, z.ZodDefault<z.ZodString>>,
        )
        .refine((keys) => {
          const bound = Object.values(keys).filter(Boolean);
          return new Set(bound).size === bound.length;
        }, 'shortcuts must be unique'),
    )
    .prefault({}),
  /** The sidebar's tab bar: its optional tabs, their order and its style (sidebar-tabs.ts). */
  sidebar: SidebarSettingsSchema,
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
      /**
       * Retired for `sidebar.tabs`: read as the Logs tab's shown only until `sidebar.tabs` names
       * it (sidebarTabs), and accepted and ignored after (ADR-0013's deprecation).
       */
      cloudTab: z.boolean().default(true),
      /** Where Cloud Logs reads; unset, the Logs tab shows its setup. */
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

const ConfigSchema = WithoutRemovedKeys.pipe(ConfigShape);
export type Config = z.infer<typeof ConfigShape>;
const BackupSettingsSchema = WithoutRemovedKeys.pipe(ConfigShape.omit({ vault: true, keys: true }));
export type BackupSettings = z.infer<typeof BackupSettingsSchema>;
export const buildBackupSettings = (input: unknown, file: string): BackupSettings =>
  parseWith(BackupSettingsSchema, input, file);
/** What a backup or a new profile carries over: everything but the vault and the keys. */
export const portableSettings = ({ vault: _, keys: __, ...settings }: Config): BackupSettings =>
  settings;

export const CONFIG_HEADER = 'Mesa profile config. Edit with `mesa config set <path> <value>`.';

/** A full config from partial input, with the schema defaults filled in. */
export const buildConfig = (input: unknown, file: string): Config =>
  parseWith(ConfigSchema, input, file);

function requireConfigFile(file: string): void {
  if (!existsSync(file)) {
    throw new MesaError('not_found', `${file} not found; run mesa init --vault <path>`);
  }
}

/**
 * The config, and the dotted paths of the keys its file holds that this Mesa does not know, as a
 * newer Mesa writes them: dropped, not refused, so a rollback still runs (#1079), and `mesa doctor`
 * names them. A known key with a bad value still fails; `mesa config set` still refuses a new one.
 */
export function readConfig(file: string): { config: Config; unknownKeys: string[] } {
  requireConfigFile(file);
  const { data, unknownKeys } = readKnownYaml(file, ConfigSchema);
  return { config: data, unknownKeys };
}

export const loadConfig = (file: string): Config => readConfig(file).config;

/** Every key value becomes `***`: the only form in which a config leaves Mesa. */
export function redactConfig(config: Config): Config {
  return {
    ...config,
    keys: Object.fromEntries(Object.keys(config.keys).map((k) => [k, REDACTED])),
  };
}

/** The value at `dotted` now; none in a file that does not validate, which a set may repair. */
function currentValue(file: string, dotted: string): unknown {
  try {
    return valueAt(loadConfig(file), dotted);
  } catch (error) {
    if (error instanceof MesaError && error.code === 'invalid_config') return undefined;
    throw error;
  }
}

/**
 * Sets one dotted path (an alias, its stored field: CONFIG_ALIASES); `value` is read as YAML
 * (`0.5`, `true`, `[a, b]`). Returns the new value,
 * redacted under `keys`, and whether it differs from the one before (defaults included).
 */
export function setConfigValue(
  file: string,
  given: string,
  value: string,
  lock: LockDeps,
  /** Throws to refuse the new config, before anything is written. */
  check?: (next: Config) => void,
): { value: unknown; changed: boolean } {
  const dotted = CONFIG_ALIASES[given] ?? given;
  const removed = REMOVED_KEYS[dotted.split('.')[0] as string];
  if (removed) throw new MesaError('invalid_config', `${file}: ${removed}`);
  const before = currentValue(file, dotted);
  const next = setYamlPath(file, ConfigSchema, dotted, parse(value), lock, check);
  return {
    value: valueAt(redactConfig(next), dotted),
    changed: !isDeepStrictEqual(before, valueAt(next, dotted)),
  };
}

/** A key's value, with an `env:VAR` reference read from `env`. */
export function resolveKey(config: Config, name: string, env: Env): string | undefined {
  const value = config.keys[name];
  return value?.startsWith('env:') ? env[value.slice(4)] : value;
}
