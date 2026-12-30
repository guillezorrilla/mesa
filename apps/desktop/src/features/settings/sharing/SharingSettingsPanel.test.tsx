// @vitest-environment happy-dom
import type { ShareGuide, ShareGuideStep, ShareProvider, ShareRow, ShareStore } from '@mesa/core';
import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { click, envelope, failure, fakeBridge, fill } from '@/lib/testing';
import { renderSettings } from '../settingsFixture';

const BUCKET = {
  kind: 's3',
  endpoint: 'https://s3.cove.example',
  bucket: 'tides',
  region: 'auto',
  prefix: 'mesa-shares/',
} as const;
const share = (over: Partial<ShareRow>): ShareRow => ({
  id: 'a'.repeat(22),
  session: 'aaaaaaaa',
  at: '2026-12-18T10:00:00.000Z',
  expiresAt: '2999-01-01T00:00:00.000Z',
  store: 'https://broker.example',
  ownServer: false,
  own: false,
  audience: 'link',
  ended: false,
  diff: true,
  title: 'Light the cove',
  project: 'lantern-cove',
  bytes: 10,
  turns: 1,
  allTurns: 1,
  files: 0,
  added: 0,
  removed: 0,
  ...over,
});

const page = (id: 'bucket' | 'key', title: string): ShareGuideStep => ({
  id,
  title,
  opens: 'It opens your buckets.',
  url: 'https://cove.example',
  lines: ['Press **Create bucket**.'],
  copy: [],
});
const guideOf = (provider: ShareProvider): ShareGuide => ({
  provider,
  label: provider === 'aws' ? 'AWS' : 'Cloudflare',
  make: 'new',
  options: {
    bucket: 'tide-pool',
    place: 'eu-west-1',
    folder: 'mesa-shares',
    days: 8,
    key: 'mesa-shares',
  },
  places: [{ id: 'eu-west-1', name: 'Dublin, Ireland' }],
  unique: 'No one else can have the same name.',
  makes: ['A private bucket'],
  needs: null,
  command: provider === 'aws' ? "bash <<'MESA'\nname='tide-pool'\nMESA" : null,
  terminal: provider === 'aws' ? { name: 'AWS CloudShell', url: 'https://cove.example' } : null,
  steps: provider === 'aws' ? [] : [page('bucket', 'Make the bucket'), page('key', 'Make the key')],
  undo: 'Delete the bucket.',
  alert: { label: 'a spending alert', url: 'https://cove.example' },
});

async function render(options: { shares?: ShareRow[]; store?: Partial<ShareStore> } = {}) {
  let store: ShareStore = {
    store: 'mesa',
    bucket: null,
    key: false,
    maxDays: 7,
    corsRule: null,
    setup: null,
    ...options.store,
  };
  let shares = options.shares ?? [];
  const stdin: (string | undefined)[] = [];
  const { bridge, calls } = fakeBridge({
    'share list': () => envelope(shares),
    'share link': () => envelope({ url: 'https://mesaai.dev/s/x' }),
    'share remove': (args) => {
      shares = shares.filter(({ id }) => id !== args.at(-1));
      return envelope({ id: args.at(-1) });
    },
    'share store show': () => envelope(store),
    'share store use': (args) => {
      store = { ...store, store: args.at(-1) as ShareStore['store'] };
      return envelope(store);
    },
    'share store set': (args, piped) => {
      stdin.push(piped);
      if (args.includes('--bucket=bad')) return failure("--bucket must be the bucket's name");
      store = { ...store, bucket: BUCKET, key: true };
      return envelope(store);
    },
    'share store guide': (args) => {
      if (args.includes('--bucket=bad'))
        return failure('A number of days from 8 to 365.', 'usage', { field: 'days' });
      return envelope(guideOf(args.at(-1) as ShareProvider));
    },
    'share store name': (args) =>
      envelope({ name: args.at(-1), state: 'taken', message: 'Taken.', suggestion: 'tide-2' }),
    'share store connect': (_, piped) => {
      stdin.push(piped);
      if (piped === 'mesa-bucket:open')
        return failure('Everyone can open this bucket.', 'usage', {
          reason: 'public',
          title: 'Everyone can open this bucket.',
          page: 'https://cove.example/bucket',
        });
      if (piped === 'wrong')
        return failure('The key does not work.', 'usage', { reason: 'credentials', step: 'key' });
      store = { ...store, store: 'own', bucket: BUCKET, key: true, setup: SETUP };
      const checks = [{ check: 'cors', ok: false, message: 'none', reason: 'cors' }];
      const tested = {
        passed: false,
        bucket: 'tides',
        checks,
        corsRule: '[{"AllowedMethods":["GET"]}]',
      };
      return envelope({ ...store, tested: { ...tested, deleteRule: null } });
    },
    'share store test': () =>
      envelope({
        passed: false,
        bucket: 'tides',
        checks: [
          { check: 'upload', ok: true },
          { check: 'cors', ok: false, message: 'add the CORS rule below', reason: 'cors' },
        ],
        corsRule: '[{"AllowedMethods":["GET"]}]',
      }),
  });
  const byTestId = await renderSettings(bridge, { category: 'sharing' });
  const shareCalls = () => calls.filter((args) => args[1] === 'share').map((args) => args.slice(2));
  return { byTestId, calls, stdin, shareCalls };
}
const radio = (id: string) => document.getElementById(id) ?? undefined;

const SETUP = {
  provider: 'aws',
  label: 'AWS',
  place: 'eu-west-1',
  placeName: 'Dublin, Ireland',
  days: 8,
  key: 'mesa-shares',
} as const;
const LINE = 'mesa-bucket:aws:tide-pool:lantern-secret:end';
const wait = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
/** A closed part of the setup keeps what was typed in it, so only the open one's button counts. */
const inOpen = (all: Iterable<HTMLElement>) => [...all].find((at) => !at.closest('[hidden]'));
const nextButton = (byTestId: (id: string) => HTMLElement[]) =>
  inOpen(byTestId('bucket-next')) as HTMLButtonElement;
const next = (byTestId: (id: string) => HTMLElement[]) => click(nextButton(byTestId));
const back = () =>
  click(inOpen([...document.querySelectorAll('button')].filter((b) => b.textContent === 'Back')));
const pick = (id: string) =>
  click(document.querySelector<HTMLElement>(`[data-testid="choice-${id}"]`) ?? undefined);
beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test('a new bucket is one command and one paste, whose secret goes on stdin alone', async () => {
  const { byTestId, calls, stdin, shareCalls } = await render();
  await click(radio('store-own'));
  // Picked, but nothing is chosen before it works.
  expect(shareCalls().filter((args) => args[1] === 'use')).toEqual([]);
  await next(byTestId);
  await next(byTestId);
  const name = document.getElementById('bucket-name') as HTMLInputElement;
  expect(name.value).toBe('tide-pool');
  await next(byTestId);
  expect(shareCalls()).toContainEqual([
    'store',
    'guide',
    '--bucket=tide-pool',
    '--place=eu-west-1',
    '--folder=mesa-shares',
    '--days=8',
    '--key=mesa-shares',
    '--',
    'aws',
  ]);
  expect(byTestId('bucket-makes')[0]?.textContent).toContain('A private bucket');
  // Its own name is taken once the command ran, which does not stop anyone who goes back.
  await back();
  await wait(450);
  expect(nextButton(byTestId).disabled).toBe(false);
  await next(byTestId);
  await next(byTestId);
  expect(nextButton(byTestId).disabled).toBe(true);
  await fill('bucket-paste', 'mesa-bucket:open');
  await next(byTestId);
  expect(byTestId('bucket-wrong')[0]?.textContent).toContain('Everyone can open this bucket');
  expect(nextButton(byTestId).textContent).toBe('Check again');
  await fill('bucket-paste', LINE);
  await next(byTestId);
  expect(stdin).toEqual(['mesa-bucket:open', LINE]);
  expect(JSON.stringify(calls)).not.toContain('lantern-secret');
  expect(document.body.innerHTML).not.toContain('lantern-secret');
  const works = [...(byTestId('bucket-works')[0]?.querySelectorAll('li') ?? [])];
  expect(works.map((li) => li.dataset.ok)).toEqual(['true', 'true', 'false']);
  expect(byTestId('bucket-cors')[0]?.textContent).toContain('AllowedMethods');
  await next(byTestId);
  expect(byTestId('bucket-facts')[0]?.textContent).toContain('Dublin, Ireland');
});

test('a provider without a terminal is one page at a time, and a wrong key leads back to its page', async () => {
  const { byTestId } = await render();
  await click(radio('store-own'));
  await pick('r2');
  await next(byTestId);
  await next(byTestId);
  await next(byTestId);
  const steps = () => byTestId('bucket-setup')[0]?.textContent;
  expect(steps()).toContain('Make the bucket (1 of 2)');
  await next(byTestId);
  expect(steps()).toContain('Make the key (2 of 2)');
  await next(byTestId);
  await fill('bucket-paste', 'wrong');
  await next(byTestId);
  await click(byTestId('bucket-wrong')[0]?.querySelector('button') ?? undefined);
  expect(steps()).toContain('Make the key (2 of 2)');
});

test('a refused option opens More options and says why, and another store has the form', async () => {
  const { byTestId, shareCalls } = await render();
  await click(radio('store-own'));
  await next(byTestId);
  await next(byTestId);
  await fill('bucket-name', 'lantern');
  await wait(450);
  expect(byTestId('bucket-setup')[0]?.textContent).toContain('Try tide-2');
  expect(nextButton(byTestId).disabled).toBe(true);
  await back();
  await pick('have');
  await next(byTestId);
  expect(nextButton(byTestId).disabled).toBe(true);
  await fill('bucket-name', 'bad');
  await next(byTestId);
  expect(shareCalls().at(-1)).toContain('--have');
  expect(document.getElementById('bucket-days')).not.toBeNull();
  expect(byTestId('bucket-setup')[0]?.textContent).toContain('A number of days from 8 to 365');
  await click(document.querySelector<HTMLElement>('[aria-label="Back to Sharing"]') ?? undefined);
  await click(radio('store-own'));
  await pick('other');
  await next(byTestId);
  await fill('bucket-name', 'tides');
  await fill('bucket-endpoint', BUCKET.endpoint);
  await fill('bucket-region', 'auto');
  await fill('bucket-access', 'AKTIDE');
  await fill('bucket-secret', 'lantern-secret');
  await click(byTestId('bucket-save')[0]);
  expect(shareCalls()).toContainEqual(['store', 'use', '--', 'own']);
});

test('a bucket that is set up says what it is, is checked, and has its days changed', async () => {
  const { byTestId, shareCalls } = await render({
    store: { store: 'own', bucket: BUCKET, key: true, setup: SETUP },
  });
  const facts = byTestId('bucket-facts')[0];
  expect(facts?.textContent).toContain('After 8 days');
  await click(byTestId('bucket-test')[0]);
  const checks = [...(byTestId('bucket-checks')[0]?.querySelectorAll('li') ?? [])];
  expect(checks.map((li) => li.dataset.ok)).toEqual(['true', 'false']);
  await click(
    document.querySelector<HTMLElement>('[aria-label="Change when old files are deleted"]') ??
      undefined,
  );
  await fill('bucket-days', '30');
  await next(byTestId);
  expect(shareCalls().at(-1)).toEqual([
    'store',
    'guide',
    '--only=rule',
    '--bucket=tides',
    '--folder=mesa-shares',
    '--days=30',
    '--key=mesa-shares',
    '--',
    'aws',
  ]);
});

test('a request link can be copied and revoked without a session', async () => {
  const request = share({
    kind: 'apiRequest',
    session: '',
    title: null,
    project: null,
    diff: null,
  });
  const { byTestId, shareCalls } = await render({ shares: [request] });
  const [row] = byTestId('share-row');
  expect(row?.textContent).toContain('API request · aaaaaaaa');
  expect(row?.textContent).not.toContain('removed');
  await click(
    row?.querySelector<HTMLElement>('[aria-label="Copy the link of API request · aaaaaaaa"]') ??
      undefined,
  );
  expect(shareCalls()).toContainEqual(['link', '--', request.id]);
  await click(
    row?.querySelector<HTMLElement>('[aria-label="Stop sharing API request · aaaaaaaa"]') ??
      undefined,
  );
  await click(byTestId('stop-sharing-sure')[0]);
  expect(shareCalls()).toContainEqual(['remove', '--', request.id]);
  expect(byTestId('share-row')).toHaveLength(0);
});

test('every share is listed with Copy and Stop sharing, an expired one with Delete alone', async () => {
  const old = share({ id: 'b'.repeat(22), title: 'Old tides', own: true, ended: true });
  const { byTestId, shareCalls } = await render({ shares: [share({}), old] });
  const [first, second] = byTestId('share-row');
  expect(first?.textContent).toContain('Light the cove');
  expect(second?.textContent).toContain('Expired');
  expect(second?.querySelectorAll('button')).toHaveLength(1);
  await click(first?.querySelector<HTMLElement>('[aria-label^="Stop sharing"]') ?? undefined);
  await click(byTestId('stop-sharing-sure')[0]);
  expect(shareCalls()).toContainEqual(['remove', '--', 'a'.repeat(22)]);
  expect(byTestId('share-row')).toHaveLength(1);
});
