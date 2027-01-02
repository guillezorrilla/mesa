// @vitest-environment happy-dom
import type { OpenPulls } from '@mesa/core';
import { act } from 'react';
import { expect, test } from 'vitest';
import { envelope, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { PullRequestField } from './PullRequestField';

const open = (fields: Partial<OpenPulls> = {}): OpenPulls => ({
  provider: 'github',
  state: 'ready',
  hasLabels: true,
  matches: 3,
  open: 3,
  more: false,
  authors: ['rosa'],
  labels: ['urgent'],
  targets: ['main'],
  ...fields,
});

/** The fields for a project whose host answers `all`, and `some` once there are limits. */
async function show(all: OpenPulls, some = all) {
  const { bridge, calls } = fakeBridge({
    'automations pulls': (args: string[]) =>
      envelope(args.some((arg) => arg.startsWith('--') && arg.includes('=')) ? some : all),
  });
  const byTestId = await renderWithMesa(
    <PullRequestField project="lantern-cove" pr="opened" onPr={() => undefined} />,
    bridge,
  );
  const limit = async (id: string, value: string) => {
    const field = document.getElementById(id) as HTMLInputElement;
    await fill(field, value);
    const typed = calls.length;
    await act(async () => {
      field.focus();
      field.blur();
    });
    return typed;
  };
  return { said: () => byTestId('automation-pulls-found')[0]?.textContent, limit, calls };
}

test('limits that match nothing open now say so, once a field is left', async () => {
  const { said, limit, calls } = await show(open(), open({ matches: 0 }));
  expect([said(), document.querySelector('option')?.value]).toEqual([undefined, 'rosa']);
  const typed = await limit('automation-label', 'urgnt');
  expect([typed, calls.length]).toEqual([1, 2]);
  expect(calls[1]).toContain('--label=urgnt');
  expect(said()).toContain('No open pull request matches now');
});

test('more than one read lists is never called none at all', async () => {
  const { said, limit } = await show(open(), open({ matches: 0, open: 100, more: true }));
  await limit('automation-author', 'rosa');
  expect(said()).toBe('None of the newest 100 open pull requests matches now.');
});

test('Bitbucket offers no label and says why', async () => {
  await show(open({ provider: 'bitbucket', hasLabels: false, labels: [] }));
  expect(document.getElementById('automation-label')).toBeNull();
  expect(document.getElementById('automation-author')).not.toBeNull();
  expect(document.body.textContent).toContain('Bitbucket have no labels');
});
