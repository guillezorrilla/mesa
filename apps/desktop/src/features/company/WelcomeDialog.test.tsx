// @vitest-environment happy-dom
import type { CompanyWelcome as Told } from '@mesa/core';
import { act } from 'react';
import { expect, test } from 'vitest';
import { click, envelope, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { CompanyWelcome } from './CompanyWelcome';

const TOLD = {
  managed: true,
  seen: false,
  company: 'Larkfield',
  sets: ['Agents ask before they act'],
  sees: ['Only your work in the profile work'],
  hides: ['What you ask an agent, and what it answers'],
  record: true,
  signIn: false,
  will: ["Mesa's scheduler goes on for work: it sends the record once an hour."],
  sends: null,
  needs: { recordKey: null, shareKey: false },
} satisfies Told;

async function render(told: Told) {
  let kept = '';
  const { bridge, calls } = fakeBridge({
    'company welcome': (args) =>
      envelope(args.includes('--continue') ? { ...told, seen: true } : told),
    'audit key': (_, stdin = '') => {
      kept = stdin;
      return envelope({ kept: 'company-record' });
    },
  });
  const byTestId = await renderWithMesa(
    <CompanyWelcome onChanged={() => {}}>
      <p data-testid="another-first-page" />
    </CompanyWelcome>,
    bridge,
  );
  await act(async () => {});
  return { byTestId, calls, kept: () => kept };
}

test('what Continue turns on is said before the press, and happens only on it', async () => {
  const { byTestId, calls } = await render(TOLD);
  const words = byTestId('company-welcome')[0]?.textContent;
  expect(words).toContain('Larkfield manages Mesa on this Mac');
  expect(words).toContain('it sends the record once an hour');
  expect(calls.flat()).not.toContain('--continue');
  expect(byTestId('another-first-page')).toEqual([]);
  await click(byTestId('company-welcome-yes')[0]);
  expect(calls.at(-1)).toEqual(['--json', 'company', 'welcome', '--continue']);
  expect(byTestId('company-welcome')).toEqual([]);
  expect(byTestId('another-first-page')).toHaveLength(1);
});

test('read before, or on a Mac no company manages, it does not open', async () => {
  expect((await render({ ...TOLD, seen: true })).byTestId('company-welcome')).toEqual([]);
  const free = await render({ managed: false, seen: true });
  expect(free.byTestId('company-welcome')).toEqual([]);
});

test("the company's key goes on stdin, never in the arguments", async () => {
  const { byTestId, calls, kept } = await render({
    ...TOLD,
    needs: { recordKey: 'one', shareKey: false },
  });
  await fill('company-record-key', 'invented-token');
  await click(byTestId('company-welcome-yes')[0]);
  expect(kept()).toBe('invented-token');
  expect(JSON.stringify(calls)).not.toContain('invented-token');
});
