import type { BotProposal, ProposalKind } from '@mesa/core';
import { describeAutomation } from '@mesa/core/browser';
import { MODES } from '../../edit/modes';
import { EVERY } from '../runWords';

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
  const when = often
    ? ` ${often}`
    : weekday
      ? ` on ${text(weekday).replace(/^./, (first) => first.toUpperCase())}`
      : '';
  return `${PRESETS[name] ?? name}${when || ' on'}`;
}

const goalWords = ({ text: goal, state }: Fields) =>
  state && state !== 'active' ? `${text(goal)} (${text(state)})` : text(goal);
const milestoneWords = (each: Fields) =>
  [goalWords(each), each.target && `target ${text(each.target)}`].filter(Boolean).join(', ');

/** One side of a proposal, as the bot's record holds it, in words; nothing reads as None. */
export function proposalWords(kind: ProposalKind, side: BotProposal['to']): string {
  if (side === null || side === undefined) return 'None';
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
  return words ? (asWritten ? words : words.charAt(0).toUpperCase() + words.slice(1)) : 'None';
}

/** How long an open proposal has left: 23h, 6d. */
export function leftWords(expiresAt: string, now: number) {
  const hours = Math.max(0, Math.round((Date.parse(expiresAt) - now) / 3_600_000));
  return hours < 1 ? 'soon' : hours < 48 ? `in ${hours}h` : `in ${Math.round(hours / 24)}d`;
}
