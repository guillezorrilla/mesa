import type { BotProposal, ProposalKind } from '@mesa/core';
import { describeAutomation, upperFirst } from '@mesa/core/browser';
import { MODES } from '../../../edit/modes';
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
        return Object.entries(value).map(preset).join(', ');
      case 'rule':
        return [
          `${text(value.name)}: ${describeAutomation(value as Parameters<typeof describeAutomation>[0])}`,
          text(value.prompt),
        ].join('\n');
      case 'permission-mode': {
        // None set is the default, trust (rust/mesa-core/src/bots/store.rs).
        const mode = value.permissionMode ?? 'trust';
        return MODES.find(([each]) => each === mode)?.[2] ?? text(mode);
      }
      case 'new-bot':
        return Object.entries(value)
          .filter(([key]) => key !== 'id')
          .map(([key, each]) => `${key}: ${text(each)}`)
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

/** What a proposal asks for, after "<bot> proposes": its kind, and a goal or a rule by its name. */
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
      return 'a change to its check-ins';
    case 'heartbeat':
      return 'a change to its Heartbeat';
    case 'model':
      return 'another model';
    case 'permission-mode':
      return 'another permission mode';
    case 'skills':
      return 'other skills';
    case 'rename':
      return `a new name, ${text(to?.name)}`;
    case 'new-bot':
      return `a new bot, ${text(to?.name)}`;
    default:
      return 'a change';
  }
}

/** How long an open proposal has left: 23h, 6d. */
export function leftWords(expiresAt: string, now: number) {
  const hours = Math.max(0, Math.round((Date.parse(expiresAt) - now) / 3_600_000));
  return hours < 1 ? 'soon' : hours < 48 ? `in ${hours}h` : `in ${Math.round(hours / 24)}d`;
}
