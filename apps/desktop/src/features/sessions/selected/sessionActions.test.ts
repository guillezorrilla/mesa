import type { ManagedRow } from '@mesa/core';
import { expect, test, vi } from 'vitest';
import { managedRow } from '@/lib/testing';
import { sessionActions } from './sessionActions';

const listed = (fields: object, sharingOff?: string) =>
  sessionActions({
    row: managedRow('aaaaaaaa', { goal: 'Chart the tide', ...fields } as never) as ManagedRow,
    commands: {} as never,
    sharingOff,
    bots: true,
    checking: false,
    onCheck: vi.fn(),
    onMessage: vi.fn(),
    onDialog: vi.fn(),
  });
const labels = (...args: Parameters<typeof listed>) =>
  listed(...args).map((group) => group.map(({ label }) => label));

test('a running session lists what it can do now, and an ended one only what is left', () => {
  const conversation = { agentSessionId: '5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11' };
  expect(labels(conversation)).toEqual([
    ['Share', 'Fork', 'Fork into a new branch', 'Hand off', 'Send to bot'],
    ['New worker', 'New terminal here', 'Open in terminal app'],
    ['Send a message', 'Run check', 'Set dependency'],
    ['Rename', 'View log', 'Stop'],
  ]);
  const ended = { ...conversation, alive: false, endedAt: '2026-12-20T10:00:00.000Z' };
  expect(labels(ended)).toEqual([
    ['Resume'],
    ['Share', 'Fork', 'Fork into a new branch', 'Send to bot'],
    ['Run check', 'Set dependency'],
    ['Rename', 'View log', 'Remove'],
  ]);
});

test('a queued session starts now or is cancelled, and is not removed', () => {
  const queued = { alive: false, lastState: { state: 'queued', confidence: 1, at: 'x' } };
  const all = labels(queued).flat();
  expect(all).toEqual(expect.arrayContaining(['Start now', 'Cancel']));
  expect(all).not.toContain('Remove');
  expect(all).not.toContain('Resume');
});

test('Share says why it is off, unless the session has a share to stop', () => {
  const share = (fields: object) =>
    listed(fields, 'Sharing is off for Lantern Cove')
      .flat()
      .find(({ label }) => label === 'Share');
  expect(share({})?.blocked).toBe('Sharing is off for Lantern Cove');
  expect(share({ shared: { id: 'x', at: 'x', expiresAt: 'x' } })?.blocked).toBeUndefined();
});

test('Send to bot is for a session with a folder of its own, and never for one a bot has', () => {
  const send = (fields: object) =>
    listed(fields)
      .flat()
      .find(({ label }) => label === 'Send to bot');
  const worktree = { path: '/w/tides', branch: 'fix/tides' };
  expect(send({ worktree })?.blocked).toBeUndefined();
  expect(send({})?.blocked).toContain('shares its folder');
  const taken = [{ project: 'lantern-cove', worktree: '/w/tides', holder: 'bbbbbbbb' }];
  expect(send({ worktree, takenOver: taken })?.blocked).toContain('Another session');
  expect(send({ worktree, bot: 'scout' })).toBeUndefined();
});

test('Antigravity forks from its Chat only', () => {
  const row = { agent: 'antigravity', agentSessionId: '5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11' };
  expect(labels({ ...row, view: 'structured' }).flat()).toContain('Fork');
  expect(labels(row).flat()).not.toContain('Fork');
});
