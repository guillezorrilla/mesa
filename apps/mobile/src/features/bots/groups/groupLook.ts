import {
  botLabel,
  EVERYONE,
  leadWords,
  type PhoneBotGroup,
  type PhoneGroup,
  type PhoneGroupMember,
  workingWords,
} from '@mesa/core/phone';
import { stateColor } from '../../sessions/sessionState';

const STATES: Record<string, { words?: string; color: string }> = {
  'needs-you': { words: 'Needs you', color: stateColor('waiting-question') },
  working: { words: 'Working', color: stateColor('working') },
  next: { words: 'Is next', color: stateColor('queued') },
};

/** A bot of a group: its name, with its role where that says more, what it does now and its dot's colour. */
export function memberLook({
  name,
  role,
  state,
  item,
}: Pick<PhoneGroupMember, 'name' | 'role' | 'state' | 'item'>) {
  const { words, color } = STATES[state] ?? { color: 'bg-muted-foreground/40' };
  const on = item && `On #${item.number} ${item.title}`;
  const own = role !== name && role;
  return {
    name: [botLabel(name), own].filter(Boolean).join(' · '),
    words: [words, on].filter(Boolean).join(' · ') || 'Nothing under way',
    color,
  };
}

/** A group in one line: who works, else who leads it. */
export const groupLine = ({
  working,
  lead,
  members,
}: Pick<PhoneBotGroup, 'working' | 'lead' | 'members'>) =>
  working.length ? workingWords(working) : leadWords(lead, members.length);

/** The bots of an open group in one line, those that need the person first. */
export function crewLine({ members, lead }: Pick<PhoneGroup, 'members' | 'lead'>) {
  const needs = members.filter(({ state }) => state === 'needs-you');
  if (needs.length)
    return {
      words: needs.length === 1 ? '1 needs you' : `${needs.length} need you`,
      needsYou: true,
    };
  const working = members.filter(({ state }) => state === 'working').map(({ name }) => name);
  return {
    words: groupLine({ working, lead, members: members.map(({ name }) => name) }),
    needsYou: false,
  };
}

/** Whom a post goes to unless the person picks another. */
export const usualTo = ({ replies, lead }: Pick<PhoneGroup, 'replies' | 'lead'>) =>
  replies === 'everyone' ? EVERYONE : (lead ?? EVERYONE);
