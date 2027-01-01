import type {
  AgentModelsReport,
  Config,
  DecisionStatus,
  DoctorReport,
  HooksStatus,
  KeptPrList,
  PrDefaults,
  PrEventList,
  PrList,
  ProfileInfo,
  ProfileRow,
  ProjectContext,
  ProjectRow,
  SessionRow,
  TmuxWindow,
  UsageReport,
  VaultStatus,
} from '@mesa/core';
import { DEFAULT_SHORTCUTS, DEFAULT_TERMINAL_PREFERENCES } from '@mesa/core/browser';
import { testLook } from './bots';
import { shownAsText } from './files';
import { envelope, failure } from './replies';

/** What `mesa agents models` gives: invented versions, so no release makes a test stale. */
const AGENT_MODELS: AgentModelsReport = {
  claude: {
    default: 'opus',
    models: [
      {
        id: 'opus',
        name: 'Opus 9.1',
        resolved: 'claude-opus-9-1',
        hint: 'Hard work',
        context: 1_000_000,
      },
      {
        id: 'sonnet',
        name: 'Sonnet 9.1',
        resolved: 'claude-sonnet-9-1',
        hint: 'Simpler tasks',
        context: 1_000_000,
      },
      {
        id: 'haiku',
        name: 'Haiku 9.1',
        resolved: 'claude-haiku-9-1',
        hint: 'Quick answers',
        context: 200_000,
      },
    ],
  },
  codex: {
    default: 'gpt-9-tern',
    models: [
      { id: 'gpt-9-gull', name: 'GPT-9-Gull', hint: 'Most capable', context: 272_000 },
      { id: 'gpt-9-tern', name: 'GPT-9-Tern', hint: 'Fast and cheap', context: 272_000 },
    ],
  },
  antigravity: {
    default: 'gemini-neon',
    models: [
      { id: 'gemini-neon', name: 'Gemini Neon' },
      { id: 'gemini-argon', name: 'Gemini Argon' },
    ],
  },
};

/** A healthy, initialised profile with no projects: each test overrides what it varies. */
export const HEALTHY: Record<string, (args: string[]) => unknown> = {
  'files open': (args) => envelope({ path: args.at(-1), in: 'mesa', opened: false }),
  'files show': shownAsText,
  'files editors': () => envelope({ editors: [] }),
  'agents models': () => envelope(AGENT_MODELS),
  'review notes': () => envelope([]),
  tasks: () => envelope({ tasks: [] }),
  gates: () => envelope({ gates: [] }),
  ports: () => envelope({ ports: [] }),
  'api draft': () => envelope({ unchanged: true }),
  'bots list': () => envelope([]),
  'bots groups': () => envelope({ groups: [] }),
  'bots needs': () => envelope({ needs: [] }),
  'bots look': (args) => envelope(testLook(args.at(-1) ?? '')),
  'bots templates': () => envelope({ templates: [], broken: [] }),
  'bots suggest': () =>
    envelope({ sessions: 0, days: 30, enough: false, estimatedCostUsd: null, suggestions: [] }),
  'advisor log': () => envelope([]),
  'slack status': () => envelope({ connected: false, status: 'disconnected' }),
  'automations list': () => envelope([]),
  'automations status': () =>
    envelope({
      installed: true,
      loaded: true,
      label: 'com.mesa.automations.default',
      plist: '/test/LaunchAgents/com.mesa.automations.default.plist',
      observations: {},
      runs: [],
    }),
  agents: () =>
    envelope({
      claude: { installed: true },
      codex: { installed: true },
      antigravity: { installed: true },
    }),
  'projects visit': (args) =>
    envelope({ name: args.at(-1), visits: 1, visitedAt: '2026-09-30T12:00:00.000Z' }),
  'skills list': () => envelope([]),
  // The launch's restore of the sessions a restart ended: none.
  'resume --all': () => envelope({ items: [] }),
  'update channel': () => envelope({ channel: 'beta' }),
  installs: () =>
    envelope({ id: '00000000-0000-4000-8000-000000000001', enabled: true, lastSentAt: null }),
  'instructions list': () => envelope([]),
  // Settings > Connections, which a settings search renders too.
  'sources list': () =>
    envelope({
      sources: [{ id: 'atlassian', label: 'Atlassian', connected: false, status: 'disconnected' }],
    }),
  // A session's details: no Decision model, so every site is off.
  'decisions status': (args) =>
    envelope({
      session: args.at(-1) ?? '',
      project: 'lantern-cove',
      model: 'none',
      off: false,
      sites: (['relevance', 'next-step', 'evidence'] as const).map((site) => ({
        site,
        mode: 'off' as const,
      })),
      deadlines: { automatic: 3000, 'on-demand': 10000 },
      packetChars: 4096,
      ready: 0,
      use: [],
    } satisfies DecisionStatus),
  // The Board's placing call beside its look, made only while a row is unsure.
  'decisions place': () => envelope({ placed: [] }),
  // Settings > Smarter decisions, which a settings search renders too.
  'decisions key list': () =>
    envelope({
      keys: [
        { provider: 'typesafe', set: false },
        { provider: 'cloudflare', set: false },
      ],
    }),
  // The project screen's Import panel.
  'import list': () => envelope({ items: [] }),
  'import status': (args) => envelope({ project: args.at(-1), progress: null }),
  // The header's bell reads the inbox on every screen.
  notifications: () => envelope([]),
  // The app asks core to push new notices to a paired phone on every session event.
  'phone push': () => envelope({ status: 'off', pushed: [], failed: [] }),
  prompts: () => envelope([]),
  profile: () => envelope({ profile: 'default', dir: '/h/.mesa/default' } satisfies ProfileInfo),
  'profile list': () => envelope([profileRow('default', { current: true, app: true })]),
  config: () =>
    envelope({
      vault: '/h/vault',
      vaultCapture: true,
      defaultAgent: 'claude',
      skills: [],
      decisions: { model: 'none', threshold: 0.7, experimental: true },
      sessions: {
        log: true,
        statusLineCost: false,
        prEvents: false,
        childReports: true,
        reportHoldSeconds: 120,
        sleepAfterMinutes: 0,
        workerSleepMinutes: 0,
        guidelines: true,
        keepAwake: 'off',
        coordinatorAllows: false,
        continueAfterLimit: false,
        botView: 'structured',
        autoName: true,
      },
      usage: {
        dailyAlertUsd: 0,
        weeklyAlertUsd: 0,
        monthlyAlertUsd: 0,
        limitWarnAt: 80,
        limits: { antigravity: 'on' },
        polling: { claude: 'on', codex: 'on' },
        prices: {},
      },
      notifications: {
        quiet: false,
        visualAlert: true,
        inputRequired: 'sound',
        automation: 'silent',
        finished: 'sound',
        subagent: 'silent',
        doctor: 'silent',
      },
      phone: { push: 'away', awayAfter: 5, finished: true },
      sharing: { enabled: true, store: 'mesa' },
      application: { warnBeforeQuit: true, backupOnClose: false },
      onboarding: {
        status: 'complete',
        step: 0,
        discovery: 'complete',
        decisionTip: 'dismissed',
        phoneBeta: 'dismissed',
        botsTour: 'dismissed',
        chatTip: 'dismissed',
        slackTip: 'dismissed',
      },
      appearance: {
        theme: 'system',
        font: 'plex',
        fontSize: 16,
        diffFontSize: 13,
        fileTreeFontSize: 14,
        density: 'comfortable',
        colorVision: 'normal',
        statusBar: true,
        statusBarLayout: 'compact',
        statusBarPercent: 'used',
        statusBarHidden: [],
      },
      sidebar: { tabStyle: 'compact', botsByProject: false },
      logs: {
        panel: true,
        cloudTab: true,
        views: [],
        prodAsk: [],
        mask: true,
        fixProjects: {},
        askModel: 'claude-opus-5-5',
        recentProjects: [],
        starredProjects: [],
      },
      terminal: { app: 'Terminal', ...DEFAULT_TERMINAL_PREFERENCES },
      editor: {
        openIn: 'mesa',
        autosave: true,
        fontSize: 13,
        tabSize: 2,
        wordWrap: true,
        markdown: 'rendered',
        vim: false,
        external: [],
      },
      worktrees: {
        location: 'profile',
        fetch: false,
        sparseDirectories: [],
        carry: [],
        setup: [],
        setupWhile: 'block',
        teardown: [],
        deleteBranch: false,
        cleanupAfterDays: 0,
      },
      shortcuts: { ...DEFAULT_SHORTCUTS },
      projects: { sort: 'name' },
      grid: { groups: [] },
      run: { permissionMode: 'acceptEdits', allowedTools: [] },
      agents: { claude: {}, codex: {}, antigravity: {} },
      git: {
        commitMessageRecipe: 'Write the commit message for: {stagedFiles}',
        pullRequestRecipe: 'Write the pull request for: {commits}',
      },
      update: {},
      keys: {},
    } satisfies Config),
  'obsidian vaults': () => envelope({ vaults: [], suggested: '/h/Documents/Mesa' }),
  'vault tidy': () => envelope({ vault: '/h/vault', total: 0, items: [], reviews: [] }),
  'vault status': () => envelope({ path: '/h/vault', ok: true, missing: [] } satisfies VaultStatus),
  'vault context': (args) =>
    envelope({
      project: args[4] ?? '',
      hub: null,
      index: [],
      notes: [],
      decisions: [],
      goals: [],
      more: '',
    } satisfies ProjectContext),
  'vault mcp': () => envelope({ tools: [] }),
  doctor: () => envelope({ healthy: true, summary: 'ready', checks: [] } satisfies DoctorReport),
  projects: () => envelope([] satisfies ProjectRow[]),
  receipts: () => envelope([]),
  // Nothing the phone queued (CONTEXT.md, Queued message), so a session panel lists none.
  'queue list': () => envelope([]),
  sessions: () => envelope([] satisfies SessionRow[]),
  // The status bar reads the plan limits on every screen: no agent installed.
  'usage limits': () => envelope({ agents: [] }),
  'company welcome': () => envelope({ managed: false, seen: true }),
  'library take': () => envelope({ joined: false }),
  'library status': () => envelope({ joined: false }),
  'library bots': () => failure('this profile has not joined a company library'),
  'library improvements': () => failure('this profile has not joined a company library'),
  'worktrees visit': () => envelope({}),
  // The Archived section's read: none, so a test's `sessions` answer is the board's alone.
  'sessions --archived': () => envelope([] satisfies SessionRow[]),
  usage: () => {
    const zero = {
      events: 0,
      input: 0,
      output: 0,
      cacheRead: 0,
      cacheWrite: 0,
      estimatedCostUsd: 0,
      excluded: 0,
    };
    return envelope({
      rows: [],
      unknown: [],
      periods: { today: zero, '7d': zero, '30d': zero, '90d': zero, month: zero },
      daily: [],
      breakdown: [],
      agents: [],
      alerts: [],
    } satisfies UsageReport);
  },
  windows: () => envelope([] satisfies TmuxWindow[]),
  'pr-events': () =>
    envelope({
      enabled: false,
      gh: { state: 'ready', version: 'gh version 2.test' },
      events: [],
      problems: [],
    } satisfies PrEventList),
  prs: () => envelope({ prs: [], blocked: [], problems: [], quiet: [] } satisfies PrList),
  'prs --kept': () =>
    envelope({
      prs: [],
      blocked: [],
      problems: [],
      quiet: [],
      readAt: null,
    } satisfies KeptPrList),
  'prs show --kept': () => envelope(null),
  'prs setup': () => envelope([]),
  'prs defaults': () => envelope({ review: 'drafts', bar: 7 } satisfies PrDefaults),
  'hooks status': () =>
    envelope({
      path: '/h/.claude/settings.json',
      installed: true,
      stale: false,
      events: {},
      codex: {
        path: '/h/.codex/hooks.json',
        installed: true,
        stale: false,
        events: {},
        trusted: {},
        hint: '',
        rulesPath: '/h/.codex/rules/mesa.rules',
        rules: true,
      },
      antigravity: {
        path: '/h/.gemini/config/hooks.json',
        installed: true,
        stale: false,
        events: { PreInvocation: true },
      },
      antigravityMounts: {
        path: '/h/.gemini/config/mcp_config.json',
        rulePath: '/h/.gemini/antigravity-cli/settings.json',
        left: false,
      },
      tmux: { socket: 'mesa-default', server: true, paneDied: true },
      needsUpdate: false,
    } satisfies HooksStatus),
};

/** A `config` answer: the healthy profile with these appearance choices over its own. */
export const appearanceConfig = (appearance: Partial<Config['appearance']>) => () => {
  const healthy = HEALTHY.config?.([]) as { data: Config };
  const data = healthy.data;
  return envelope({ ...data, appearance: { ...data.appearance, ...appearance } });
};

/** The healthy config with these editor settings. */
export const editorConfig = (editor: Partial<Config['editor']>) => () => {
  const { data } = appearanceConfig({})() as { data: Config };
  return envelope({ ...data, editor: { ...data.editor, ...editor } });
};

/** A `profile list` row: an idle profile with its own vault, as the others are unless told. */
export const profileRow = (name: string, row: Partial<ProfileRow> = {}): ProfileRow => ({
  name,
  dir: `/h/.mesa/${name}`,
  vault: `/h/vault-${name}`,
  projects: 0,
  liveSessions: 0,
  lastUsed: '2026-10-08T10:00:00.000Z',
  current: false,
  app: false,
  ...row,
});
