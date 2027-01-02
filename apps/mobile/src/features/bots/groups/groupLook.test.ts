import { expect, test } from 'vitest';
import { crewLine, groupLine, memberLook, usualTo } from './groupLook';

const member = (name: string, state: string) => ({ name, state, session: null });

test('a group says who needs the person, then who works, then who leads', () => {
  const members = [member('scout', 'needs-you'), member('reef', 'working')];
  expect(crewLine({ members, lead: 'scout' })).toEqual({ words: '1 needs you', needsYou: true });
  expect(crewLine({ members: members.slice(1), lead: 'scout' }).words).toBe('Reef is working');
  expect(crewLine({ members: [member('reef', 'idle')], lead: 'scout' }).words).toBe('Scout leads');
  expect(groupLine({ working: [], lead: null, members: [] })).toBe('No bots left');
});

test('a bot says what it is on, and one a newer Mac says something new of rests', () => {
  const item = { id: 't1', number: 4, title: 'Pay' };
  expect(memberLook({ name: 'reef', state: 'working', item }).words).toBe('Working · On #4 Pay');
  expect(memberLook({ name: 'reef', state: 'dreaming' }).words).toBe('Nothing under way');
  expect(memberLook({ name: 'reef', role: 'developer', state: 'idle' }).name).toBe(
    'Reef · developer',
  );
  expect(memberLook({ name: 'lead', role: 'lead', state: 'idle' }).name).toBe('Lead');
});

test('a post goes to whom the group answers by', () => {
  expect(usualTo({ replies: 'lead', lead: 'scout' })).toBe('scout');
  expect(usualTo({ replies: 'everyone', lead: 'scout' })).toBe('everyone');
});
