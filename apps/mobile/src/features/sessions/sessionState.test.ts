import { expect, test } from 'vitest';
import { groupOf, rowLook, stateColor, stateWords } from './sessionState';

test('a state groups, reads and colours as Mesa shows it', () => {
  expect(groupOf('waiting-permission')).toBe('needs-you');
  expect(groupOf('queued')).toBe('working');
  expect(groupOf('some-new-state')).toBe('done');
  expect(stateWords('waiting-permission')).toBe('Asks permission');
  expect(stateWords('later')).toBe('later');
  expect(stateColor('idle', true)).toBe('bg-state-unread');
  expect(stateColor('idle')).toBe('bg-state-done');
  expect(stateColor('queued')).toBe('border-2 border-state-working');
  expect(stateColor('failed', true)).toBe('bg-state-failed');
});

test("a row's words add to its group's heading: Done rows never say Idle, a failed one says so", () => {
  const words = (state: string, unread = false) => rowLook({ state, unread }, groupOf(state)).words;
  expect(words('idle')).toBeUndefined();
  expect(words('done')).toBeUndefined();
  expect(words('working', true)).toBeUndefined();
  expect(words('idle', true)).toBe('New');
  expect(words('failed', true)).toBe('Failed');
  expect(words('queued')).toBe('Queued');
  expect(words('waiting-question')).toBe('Asks a question');
  // A coordinator that its worker put under another heading says its own state.
  expect(rowLook({ state: 'idle', unread: false }, 'working').words).toBe('Done');
  expect(rowLook({ state: 'working', unread: false }, 'needs-you').words).toBe('Working');
});
