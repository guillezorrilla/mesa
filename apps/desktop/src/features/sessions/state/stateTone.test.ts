import { AGENT_STATES } from '@mesa/core/browser';
import { expect, test } from 'vitest';
import { stateTone } from './stateTone';

test('each state has one colour, its own token, for words, icons and the bar', () => {
  const own = { working: 'working', idle: 'idle', done: 'done', failed: 'failed' } as const;
  for (const [state, token] of Object.entries(own)) {
    expect(stateTone(state as keyof typeof own).ink).toBe(`text-state-${token}`);
    expect(stateTone(state as keyof typeof own).fill).toBe(`bg-state-${token}`);
  }
  for (const state of ['waiting-permission', 'waiting-question'] as const) {
    expect(stateTone(state).ink).toBe('text-state-waiting');
    expect(stateTone(state).fill).toBe('bg-state-waiting');
  }
  // Mesa's own states stay uncoloured; every agent state has a tone.
  expect(stateTone('queued').ink).toBe('text-muted-foreground');
  expect(stateTone('stopped').ink).toBe('text-muted-foreground');
  for (const state of AGENT_STATES) expect(stateTone(state).ink).toMatch(/^text-/);
});
