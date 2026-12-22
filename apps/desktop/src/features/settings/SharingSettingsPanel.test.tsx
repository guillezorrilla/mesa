// @vitest-environment happy-dom
import type { ShareRow, ShareStore } from '@mesa/core';
import { expect, test } from 'vitest';
import { click, envelope, failure, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { SettingsDialog } from './SettingsDialog';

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
  own: false,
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

async function render(options: { shares?: ShareRow[]; store?: Partial<ShareStore> } = {}) {
  let store: ShareStore = {
    store: 'mesa',
    bucket: null,
    key: false,
    maxDays: 7,
    corsRule: null,
    ...options.store,
  };
  let shares = options.shares ?? [];
  const stdin: (string | undefined)[] = [];
  const { bridge, calls } = fakeBridge({
    'share list': () => envelope(shares),
    'share link': () => envelope({ url: 'https://mesa-hq.pages.dev/s/x' }),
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
  const byTestId = await renderWithMesa(
    <SettingsDialog
      open
      category="sharing"
      onOpenChange={() => {}}
      doctorBusy={false}
      onRecheck={() => {}}
      onNavigate={() => {}}
      onReplayTour={() => {}}
      onChanged={() => {}}
    />,
    bridge,
  );
  const shareCalls = () => calls.filter((args) => args[1] === 'share').map((args) => args.slice(2));
  return { byTestId, calls, stdin, shareCalls };
}
const radio = (id: string) => document.getElementById(id) ?? undefined;

test('your own bucket is saved with its key on stdin alone, chosen, and tested check by check', async () => {
  const { byTestId, calls, stdin, shareCalls } = await render();
  expect(byTestId('bucket-form')).toEqual([]);
  await click(radio('store-own'));
  // Picked, but nothing is chosen before it is set up.
  expect(shareCalls().filter((args) => args[1] === 'use')).toEqual([]);
  const button = (id: string) => byTestId(id)[0] as HTMLButtonElement;
  expect(button('bucket-test').disabled).toBe(true);
  await fill('bucket-name', 'tides');
  await fill('bucket-endpoint', BUCKET.endpoint);
  await fill('bucket-region', 'auto');
  expect(button('bucket-save').disabled).toBe(true);
  await fill('bucket-access', 'AKTIDE');
  await fill('bucket-secret', 'lantern-secret');
  await click(button('bucket-save'));
  expect(shareCalls()).toContainEqual([
    'store',
    'set',
    '--bucket=tides',
    `--endpoint=${BUCKET.endpoint}`,
    '--region=auto',
    '--',
    's3',
  ]);
  expect(shareCalls()).toContainEqual(['store', 'use', '--', 'own']);
  expect(stdin).toEqual(['AKTIDE\nlantern-secret\n']);
  expect(JSON.stringify(calls)).not.toContain('lantern-secret');
  expect(document.body.innerHTML).not.toContain('lantern-secret');
  await click(button('bucket-test'));
  const checks = [...(byTestId('bucket-checks')[0]?.querySelectorAll('li') ?? [])];
  expect(checks.map((li) => li.dataset.ok)).toEqual(['true', 'false']);
  expect(byTestId('bucket-cors')[0]?.textContent).toContain('AllowedMethods');
});

test('a bucket that is set up is chosen at once, and an edited one is saved before a test', async () => {
  const { byTestId, shareCalls } = await render({ store: { bucket: BUCKET, key: true } });
  await click(radio('store-own'));
  expect(shareCalls()).toContainEqual(['store', 'use', '--', 'own']);
  const button = (id: string) => byTestId(id)[0] as HTMLButtonElement;
  expect(button('bucket-test').disabled).toBe(false);
  await fill('bucket-name', 'bad');
  expect(button('bucket-test').disabled).toBe(true);
  await click(button('bucket-save'));
  expect(byTestId('bucket-form')[0]?.textContent).toContain("--bucket must be the bucket's name");
});

test('every share is listed with Copy and Stop sharing, an expired one with Delete alone', async () => {
  const old = share({ id: 'b'.repeat(22), title: 'Old tides', own: true, ended: true });
  const { byTestId, shareCalls } = await render({ shares: [share({}), old] });
  const [first, second] = byTestId('share-row');
  expect(first?.textContent).toContain('Light the cove');
  expect(second?.textContent).toContain('Expired');
  expect(second?.querySelectorAll('button')).toHaveLength(1);
  await click(first?.querySelector<HTMLElement>('[aria-label^="Stop sharing"]') ?? undefined);
  expect(shareCalls()).toContainEqual(['remove', '--', 'a'.repeat(22)]);
  expect(byTestId('share-row')).toHaveLength(1);
});
