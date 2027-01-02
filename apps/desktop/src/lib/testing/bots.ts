import type { Bot, BotDetail, BotItem, BotItems, BotLook, BotRuns } from '@mesa/core';

const AT = '2026-12-15T09:00:00.000Z';

/** A bot of `mesa bots list`, invented. */
export const testBot = (name: string, extra: Partial<Bot> = {}): Bot => ({
  id: `bot-${name}`,
  name,
  avatar: 'fox-blue',
  agent: 'claude',
  permissionMode: 'ask',
  usesWorkers: true,
  maxWorkers: 2,
  skills: [],
  branchPrefix: 'bot/',
  budgetUsdPerWeek: 0,
  staleDays: 0,
  showInSessions: false,
  muted: false,
  notices: ['needs-you', 'finished', 'failed'],
  overview: false,
  passTo: [],
  ...extra,
});

/** How a rule that never ran is doing. */
export const NO_RUNS: BotRuns = { next: null, last: null, weeklyCost: null };

/** What `mesa bots look` says of a bot that never looked around. */
export const testLook = (bot: string, extra: Partial<BotLook> = {}): BotLook => ({
  bot,
  every: 'off',
  weekdays: true,
  focus: null,
  next: null,
  last: null,
  weeklyCost: null,
  readsOnly: true,
  suggestions: [],
  ...extra,
});

/** What `mesa bots show` says of `bot`. */
export const testBotDetail = (bot: Bot, extra: Partial<BotDetail> = {}): BotDetail => ({
  ...bot,
  purpose: 'Keeps CI on main green.',
  memory: [],
  note: `bots/${bot.name}.md`,
  goals: [],
  waiting: [],
  waits: [],
  proactive: {
    heartbeat: { ...NO_RUNS, on: false },
    daily: { ...NO_RUNS, on: false },
    weekly: { ...NO_RUNS, on: false },
    monthly: { ...NO_RUNS, on: false },
  },
  rules: [],
  asks: {
    on: true,
    label: `bot:${bot.name}`,
    mention: `@mesa ${bot.name}`,
    askers: [],
    places: [],
  },
  ...extra,
});

/** One item of a bot, planned unless told. */
export const testItem = (number: number, title: string, extra: Partial<BotItem> = {}): BotItem => ({
  id: `t-${number}`,
  number,
  title,
  group: 'planned',
  state: 'ready',
  doneMeans: 'It is so, with a test',
  deps: [],
  links: [],
  workers: [],
  needs: [],
  createdAt: AT,
  unread: false,
  ...extra,
});

/** `items` in their groups, as `mesa bots items` gives them. */
export const itemGroups = (bot: string, items: readonly BotItem[]): BotItems => {
  const of = (group: BotItem['group']) => items.filter((item) => item.group === group);
  const closed = of('closed');
  return {
    bot,
    needsYou: of('needsYou'),
    inProgress: of('inProgress'),
    findings: of('findings'),
    planned: of('planned'),
    closed: closed.slice(0, 12),
    closedCount: closed.length,
  };
};
