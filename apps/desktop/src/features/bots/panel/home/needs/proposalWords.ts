import type { BotProposal, ProposalKind } from '@mesa/core';
import { AGENT_LABELS, type Agent, describeAutomation, upperFirst } from '@mesa/core/browser';
import { botLabel } from '../../../botName';
import { MODES, widened } from '../../../edit/modes';
import { EVERY } from '../../runWords';

type Fields = Record<string, unknown>;
const text = (value: unknown) =>
  Array.isArray(value)
    ? value.join(', ')
    : value === null || value === undefined
      ? ''
      : String(value);
const PRESETS: Record<string, string> = {
  heartbeat: 'Heartbeat',
  daily: 'daily check-in',
  weekly: 'weekly check-in',
  monthly: 'monthly check-in',
};

function preset([name, choice]: [string, unknown]) {
  // A wake the bot never had is null.
  const { on, every, weekday } = (choice ?? {}) as Fields;
  if (!on) return `${PRESETS[name] ?? name} off`;
  const often = EVERY.find(([each]) => each === every)?.[1].toLowerCase();
  const when = often ? ` ${often}` : weekday ? ` on ${upperFirst(text(weekday))}` : '';
  return `${PRESETS[name] ?? name}${when || ' on'}`;
}

const presets = (side: BotProposal['to']) =>
  Object.entries((side ?? {}) as Fields)
    .map(preset)
    .join(', ');
// None set is the default, trust (rust/mesa-core/src/bots/store.rs).
const modeOf = (side: BotProposal['to']) =>
  MODES.find(([mode]) => mode === (((side ?? {}) as Fields).permissionMode ?? 'trust'));

/** A new bot's fields whose name is not their key in words. */
const FIELDS: Record<string, string> = {
  permissionMode: 'Permissions',
  budgetUsdPerWeek: 'Weekly budget',
};
/** One field of a new bot, as its settings name it. */
function fieldWords([key, value]: [string, unknown]) {
  const name =
    FIELDS[key] ?? upperFirst(key.replace(/[A-Z]/g, (letter) => ` ${letter.toLowerCase()}`));
  const said =
    key === 'name'
      ? botLabel(text(value))
      : key === 'agent'
        ? (AGENT_LABELS[value as Agent] ?? text(value))
        : key === 'permissionMode'
          ? (modeOf({ permissionMode: value })?.[1] ?? text(value))
          : typeof value === 'boolean'
            ? value
              ? 'Yes'
              : 'No'
            : text(value);
  return said && `${name}: ${said}`;
}

const goalWords = ({ text: goal, state }: Fields) =>
  state && state !== 'active' ? `${text(goal)} (${text(state)})` : text(goal);
const milestoneWords = (each: Fields) =>
  [goalWords(each), each.target && `target ${text(each.target)}`].filter(Boolean).join(', ');

/** What a side reads as when the record holds none of it. */
const NONE: Partial<Record<ProposalKind, string>> = {
  goal: 'No goal',
  milestones: 'Not there yet: a new milestone, the others stay',
  rule: 'No rule',
  'new-bot': 'No bot',
};

/** One side of a proposal, as the bot's record holds it, in words; nothing reads as None. */
export function proposalWords(kind: ProposalKind, side: BotProposal['to']): string {
  const none = NONE[kind] ?? 'None';
  if (side === null || side === undefined) return none;
  const value = side as Fields;
  const said = () => {
    switch (kind) {
      case 'goal':
        return goalWords(value);
      case 'milestones':
        return ((value.milestones ?? []) as Fields[]).map(milestoneWords).join('\n');
      case 'check-ins':
      case 'heartbeat':
        return presets(value);
      case 'rule':
        return [
          `${text(value.name)}: ${describeAutomation(value as Parameters<typeof describeAutomation>[0])}`,
          text(value.prompt),
        ].join('\n');
      case 'permission-mode':
        return modeOf(value)?.[2] ?? text(value.permissionMode);
      case 'new-bot':
        return Object.entries(value)
          .filter(([key]) => key !== 'id')
          .map(fieldWords)
          .filter(Boolean)
          .join('\n');
      default:
        return Object.values(value).map(text).filter(Boolean).join(', ') || 'The default';
    }
  };
  const words = said();
  // A model, a skill and a name read as they are written.
  const asWritten = kind === 'model' || kind === 'skills' || kind === 'rename';
  return words ? (asWritten ? words : upperFirst(words)) : none;
}

/** What a proposal asks for, after "<bot> proposes": its kind, and a goal or a rule by its name, and the value where that says it all. */
export function proposalTitle(proposal: BotProposal): string {
  const from = (proposal.from ?? null) as Fields | null;
  const to = (proposal.to ?? null) as Fields | null;
  const quoted = (value: unknown) => `"${text(value)}"`;
  switch (proposal.kind) {
    case 'goal':
      if (!from) return `a new goal, ${quoted(to?.text)}`;
      if (!to) return `removing the goal ${quoted(from.text)}`;
      return `a change to the goal ${quoted(from.text)}`;
    case 'milestones': {
      const count = ((to?.milestones ?? []) as unknown[]).length;
      const goal = proposal.goalText ? quoted(proposal.goalText) : 'its goal';
      return `${count === 1 ? 'a milestone' : 'milestones'} for ${goal}`;
    }
    case 'rule':
      if (!from) return `a new rule, ${text(to?.name)}`;
      if (!to) return `removing the rule ${text(from.name)}`;
      return `a change to the rule ${text(from.name)}`;
    case 'check-ins':
    case 'heartbeat':
      return presets(to) || 'a change to when it wakes';
    case 'model':
      return `another model, ${proposalWords('model', to)}`;
    case 'permission-mode':
      return `another permission mode, ${modeOf(to)?.[1] ?? text(to?.permissionMode)}`;
    case 'skills':
      return `other skills, ${proposalWords('skills', to)}`;
    case 'rename':
      return `a new name, ${botLabel(text(to?.name))}`;
    case 'new-bot':
      return `a new bot, ${botLabel(text(to?.name))}`;
    default:
      return 'a change';
  }
}

/** Whether the title of `proposal` is the whole change, so it can be answered with no more read. */
export function titleSaysAll({ kind, from, to }: BotProposal): boolean {
  if (kind === 'goal') return !from || !to;
  if (kind === 'rule') return !to;
  return kind !== 'milestones' && kind !== 'new-bot';
}

/** What a proposal that widens would let its bot do, in the words the person agrees to. */
export function couldThen({ kind, bot, to }: BotProposal): string {
  const label = botLabel(bot);
  switch (kind) {
    case 'permission-mode':
      return widened(label, modeOf(to)?.[0] ?? 'trust').join('. ');
    case 'check-ins':
    case 'heartbeat':
      return `${label} could then start work by itself at these times, without asking you. Each time uses your plan.`;
    case 'rule':
      return `${label} could then start work by itself each time this rule fires, without asking you. Each time uses your plan.`;
    case 'new-bot':
      return `${label} could then add this bot, which works beside your others and uses your plan.`;
    default:
      return `${label} could then do more without asking you.`;
  }
}

/** How long an open proposal has left: 23h, 6d. */
export function leftWords(expiresAt: string, now: number) {
  const hours = Math.max(0, Math.round((Date.parse(expiresAt) - now) / 3_600_000));
  return hours < 1 ? 'soon' : hours < 48 ? `in ${hours}h` : `in ${Math.round(hours / 24)}d`;
}
