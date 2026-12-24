// @vitest-environment happy-dom
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import type { FileTarget } from '@/features/files/tabs/tab';
import { deferred, fakeBridge, filesFound, fill, press, renderWithMesa } from '@/lib/testing';
import { QuickOpen } from './QuickOpen';

const opened: FileTarget[] = [];
beforeEach(() => void opened.splice(0));
const dialog = () => (
  <QuickOpen
    project="lantern-cove"
    checkout="/tmp/feature"
    onOpen={(target) => opened.push(target)}
    onClose={() => {}}
  />
);
const field = () => document.querySelector<HTMLInputElement>('[aria-label="Go to file"]');
const type = (text: string) => fill(field() as HTMLInputElement, text);
const files = () =>
  [...document.querySelectorAll('[data-testid="quick-open-file"]')].map((row) => row.textContent);

test('typing lists the files that fit with their letters marked, and Enter opens one at a line', async () => {
  const { bridge } = fakeBridge({ 'files find': filesFound('src/tide.ts', 'docs/reef.md') });
  await renderWithMesa(dialog(), bridge);
  expect(files()).toEqual(['tide.tssrc', 'reef.mddocs']);
  await type('tide:42');
  expect(files()).toEqual(['tide.tssrc']);
  expect(document.querySelector('mark')?.textContent).toBe('tide');
  await press(field(), 'Enter');
  expect(opened).toEqual([
    { checkout: '/tmp/feature', path: 'src/tide.ts', line: 42, focus: true },
  ]);
});

test('a late answer to older letters replaces nothing, and Enter waits for the newer one', async () => {
  const find = filesFound('src/tide.ts', 'src/reef.ts');
  const held = { ti: deferred(), reef: deferred() };
  const { bridge } = fakeBridge({
    'files find': (args) => held[args.at(-1) as 'ti']?.promise ?? find(args),
  });
  await renderWithMesa(dialog(), bridge);
  await type('ti');
  await type('reef');
  await press(field(), 'Enter');
  expect(opened).toEqual([]);
  await act(async () => held.reef.resolve(find(['reef'])));
  expect(opened.map(({ path }) => path)).toEqual(['src/reef.ts']);
  await act(async () => held.ti.resolve(find(['ti'])));
  expect(files()).toEqual(['reef.tssrc']);
});

test('more typing after Enter takes it back: the older letters open nothing', async () => {
  const find = filesFound('src/tide.ts', 'src/reef.ts');
  const slow = deferred();
  const { bridge } = fakeBridge({
    'files find': (args) => (args.at(-1) === 'ti' ? slow.promise : find(args)),
  });
  await renderWithMesa(dialog(), bridge);
  await type('ti');
  await press(field(), 'Enter');
  await type('reef');
  await act(async () => slow.resolve(find(['ti'])));
  expect(opened).toEqual([]);
});
