// @vitest-environment happy-dom
import type { ManagedRow, SharePreview, ShareRow } from '@mesa/core';
import { useState } from 'react';
import { expect, test } from 'vitest';
import { type Company, companyOf } from '@/features/organization/company';
import {
  choose,
  click,
  envelope,
  failure,
  fakeBridge,
  managedRow,
  renderWithMesa,
} from '@/lib/testing';
import { ShareDialog } from './ShareDialog';
import { sharingOff, until } from './shareWords';

const larkfield = (sharing: { audience?: 'company'; companyKeys?: number }) =>
  companyOf({
    managed: Object.keys(sharing).map((key) => `sharing.${key}`),
    managedOnly: { org: { name: 'Larkfield' }, sharing },
  });

const ID = 's'.repeat(22);
const URL = `https://mesaai.dev/s/${ID}#${'K'.repeat(43)}`;
const row = managedRow('aaaaaaaa') as ManagedRow;
const holds = { bytes: 48_000, turns: 6, allTurns: 6, files: 4, added: 96, removed: 21 };
const preview = (over: Partial<SharePreview> = {}) =>
  failure('Nothing was sent: pass --yes to send it', 'usage', {
    ...holds,
    reason: 'not_agreed',
    title: 'Light the cove',
    steps: 23,
    replaced: 2,
    own: false,
    ownServer: false,
    audience: 'link',
    days: 7,
    ...over,
  });
const shared: ShareRow = {
  ...holds,
  id: ID,
  session: row.id,
  at: '2026-12-18T10:00:00.000Z',
  expiresAt: '2999-01-01T00:00:00.000Z',
  store: 'https://broker.example',
  own: false,
  ownServer: false,
  audience: 'link',
  ended: false,
  diff: true,
  title: 'Light the cove',
  project: 'lantern-cove',
};

async function dialog(
  options: {
    shares?: ShareRow[];
    preview?: (args: string[]) => unknown;
    make?: () => unknown;
    off?: string;
    key?: boolean;
    company?: Company;
  } = {},
) {
  let shares = options.shares ?? [];
  const closed: true[] = [];
  const { bridge, calls } = fakeBridge({
    'share list': () => envelope(shares),
    'share link': () => envelope({ url: URL }),
    'share store show': () =>
      envelope({
        store: 'mesa',
        bucket: options.key ? { kind: 'gcs' } : null,
        key: options.key ?? false,
        maxDays: 7,
        corsRule: null,
      }),
    'share update': (args) => {
      if (!args.includes('--yes')) return preview({ allTurns: 8, turns: 8 });
      shares = [{ ...shared, allTurns: 8 }];
      return envelope({ id: ID, url: URL });
    },
    'share remove': () => {
      shares = [];
      return envelope({ id: ID });
    },
    share: (args) => {
      if (!args.includes('--yes'))
        return options.preview?.(args) ?? preview({ own: args.includes('--store=own') });
      const made = options.make?.();
      if (made) return made;
      shares = [shared];
      return envelope({ id: ID, url: URL });
    },
  });
  const byTestId = await renderWithMesa(
    <ShareDialog
      row={row}
      off={options.off}
      company={options.company}
      onChanged={() => {}}
      onClose={() => closed.push(true)}
    />,
    bridge,
  );
  return { byTestId, calls, closed, sent: () => calls.filter((args) => args.includes('--yes')) };
}

test('Share says what leaves, sends only on Share, then shows the link', async () => {
  const { byTestId, sent } = await dialog();
  const leaves = byTestId('share-leaves')[0]?.textContent;
  for (const said of ['All 6 turns', '23 commands', '4 files +96 -21', '2 secrets found'])
    expect(leaves).toContain(said);
  expect(document.body.textContent).toContain('48.0 KB, encrypted on this Mac');
  await choose(
    document.querySelector<HTMLElement>('[aria-label="Turns to share"]') ?? undefined,
    '2',
  );
  await click(byTestId('share-diff')[0]);
  await choose(byTestId('share-days')[0], '30');
  expect(sent()).toEqual([]);
  await click(byTestId('share-submit')[0]);
  expect(sent()).toEqual([
    ['--json', 'share', '--yes', '--last=2', '--no-diff', '--expires=30', '--', row.id],
  ]);
  expect(byTestId('share-link')[0]?.textContent).toBe(URL);
});

test('your own bucket is offered once it is set up, for 7 days at most', async () => {
  const none = await dialog();
  const option = (byId: typeof none.byTestId) =>
    byId('share-store')[0]?.querySelector<HTMLOptionElement>('option[value=own]');
  expect(option(none.byTestId)?.disabled).toBe(true);
  const { byTestId, sent } = await dialog({ key: true });
  await choose(byTestId('share-days')[0], '30');
  await choose(byTestId('share-store')[0], 'own');
  expect(
    [...(byTestId('share-days')[0]?.querySelectorAll('option') ?? [])].map((o) => o.value),
  ).toEqual(['1', '3', '7']);
  expect(document.body.textContent).toContain('You pay your provider for each download');
  await click(byTestId('share-submit')[0]);
  expect(sent()[0]).toEqual([
    '--json',
    'share',
    '--yes',
    '--store=own',
    '--expires=7',
    '--',
    row.id,
  ]);
});

test('with a company key a person chooses who can open it, the company first', async () => {
  const said = (args: string[]) =>
    preview({ audience: args.includes('--audience=link') ? 'link' : 'company' });
  const company = larkfield({ companyKeys: 1 });
  const { byTestId, sent } = await dialog({ company, preview: said });
  const text = () => byTestId('share-dialog')[0]?.textContent;
  const menu = byTestId('share-audience')[0] as HTMLSelectElement;
  expect(menu.value).toBe('company');
  expect(byTestId('share-leaves')[0]?.firstElementChild?.textContent).toContain('Who can open it');
  expect(text()).toContain('People at Larkfield can read it until');
  await choose(menu, 'link');
  expect(text()).toContain('Anyone with the link can read it until');
  await click(byTestId('share-submit')[0]);
  expect(sent()[0]).toContain('--audience=link');
});

test('a company that decides who can open it is named in the place of the menu', async () => {
  const company = larkfield({ audience: 'company', companyKeys: 1 });
  const all = { company, preview: () => preview({ audience: 'company' }) };
  const { byTestId, sent } = await dialog(all);
  expect(byTestId('share-audience')).toEqual([]);
  const line = byTestId('share-leaves')[0]?.firstElementChild?.textContent;
  expect(line).toContain('People at Larkfield, in Mesa on their work Mac');
  expect(line).toContain('Set by Larkfield');
  await click(byTestId('share-submit')[0]);
  expect(sent()[0]?.some((arg) => arg.startsWith('--audience'))).toBe(false);
  // One made before the rule can only be stopped.
  const older = await dialog({ ...all, shares: [shared] });
  expect(older.byTestId('share-update')).toEqual([]);
  expect(older.byTestId('share-stop')).toHaveLength(1);
  const text = older.byTestId('shared-dialog')[0]?.textContent;
  expect(text).toContain('Anyone with the link can read it');
  expect(text).toContain('Larkfield now allows only shares for its own people');
});

test('without a company there is no line about one', async () => {
  for (const company of [undefined, larkfield({})]) {
    const { byTestId } = await dialog({ company });
    expect(byTestId('share-leaves')[0]?.textContent).not.toContain('Who can open it');
  }
});

test('a store that refuses says why in words, and nothing is shared', async () => {
  const { byTestId } = await dialog({
    make: () =>
      failure('this network has sent ... mesa share --out', 'internal', {
        reason: 'daily_limit',
        resetsAt: '2026-12-22T00:00:00.000Z',
      }),
  });
  await click(byTestId('share-submit')[0]);
  const said = byTestId('share-error')[0]?.textContent;
  expect(said).toContain('used up. Try again after');
  expect(said).not.toContain('--out');
  expect(byTestId('share-link')).toEqual([]);
});

test('a session too big to share says so first, with a press that makes it fit', async () => {
  const { byTestId, calls } = await dialog({
    preview: (args) =>
      args.includes('--last=20')
        ? undefined
        : failure('too big', 'usage', {
            reason: 'too_large',
            bytes: 2_100_000,
            maxBytes: 1_000_000,
            allTurns: 60,
          }),
  });
  const text = () => byTestId('share-dialog')[0]?.textContent;
  expect(text()).toContain('This session is too big to share');
  expect(text()).toContain('Nothing is shared yet');
  expect(text()).not.toContain('Anyone with the link can read it');
  expect(byTestId('share-submit')[0]?.hasAttribute('disabled')).toBe(true);
  const smaller = [...document.querySelectorAll('button')].find(
    (button) => button.textContent === 'Share the last 20 turns instead',
  );
  await click(smaller);
  expect(calls.some((args) => args.includes('--last=20'))).toBe(true);
  expect(byTestId('share-too-big')).toEqual([]);
  expect(byTestId('share-submit')[0]?.hasAttribute('disabled')).toBe(false);
});

test.each([
  [
    'a few long turns',
    { bytes: 5_000_000, maxBytes: 1_000_000, allTurns: 4 },
    'Share the last turn instead',
  ],
  ['no sizes', { allTurns: 60 }, 'Share the last 20 turns instead'],
])('one too big with %s still has each way to make it smaller', async (_, sizes, fewer) => {
  await dialog({ preview: () => failure('too big', 'usage', { reason: 'too_large', ...sizes }) });
  const offered = [...document.querySelectorAll('[data-testid=share-too-big] button')];
  expect(offered.map((button) => button.textContent)).toEqual([fewer, 'Leave the diff out']);
});

test('a link that opens only in Mesa says so beside it', async () => {
  const words = async (over: Partial<ShareRow>) => {
    const { byTestId } = await dialog({ shares: [{ ...shared, ...over }] });
    return byTestId('shared-dialog').at(-1)?.textContent;
  };
  expect(await words({})).not.toContain('not in a browser');
  const own = await words({ ownServer: true });
  expect(own).toContain('The link opens in Mesa, not in a browser.');
  expect(own).not.toContain("Mesa's store");
});

test('a shared session updates under its link and stops', async () => {
  const { byTestId, sent, calls, closed } = await dialog({ shares: [shared] });
  const text = () => byTestId('shared-dialog')[0]?.textContent;
  expect(text()).toContain('2 turns since you shared');
  expect(text()).toContain('6 turns, 4 files +96 -21, 48.0 KB');
  await click(byTestId('share-update')[0]);
  expect(sent()).toEqual([['--json', 'share', 'update', '--yes', '--', row.id]]);
  expect(text()).toContain('No new turns since you shared');
  await click(byTestId('share-stop')[0]);
  expect(calls).not.toContainEqual(['--json', 'share', 'remove', '--', ID]);
  await click(byTestId('stop-sharing-sure')[0]);
  expect(calls).toContainEqual(['--json', 'share', 'remove', '--', ID]);
  expect(closed).toEqual([true]);
  expect(JSON.stringify(calls)).not.toContain('KKKK');
});

test('where sharing is off nothing is counted or sent, and a share made before can be stopped', async () => {
  const off = 'Sharing is off in Settings > Sharing';
  const none = await dialog({ off });
  expect(none.byTestId('share-dialog')[0]?.textContent).toContain(off);
  expect(none.calls.filter((args) => args[1] === 'share' && args[2] !== 'list')).toEqual([]);
  const { byTestId } = await dialog({ off, shares: [shared] });
  expect(byTestId('share-update')).toEqual([]);
  expect(byTestId('share-stop')).toHaveLength(1);
});

test('the profile or any of the projects of a session can keep it unshared', () => {
  const projects = [{ name: 'lantern-cove', label: 'Lantern Cove', overrides: { sharing: false } }];
  const sharing = { enabled: true, store: 'mesa' } as const;
  const on = { sharing };
  const off = { sharing: { ...sharing, enabled: false } };
  expect(sharingOff(row, off, [])).toContain('Settings > Sharing');
  const company = { managed: ['sharing.enabled'], managedOnly: { org: { name: 'Larkfield' } } };
  expect(sharingOff(row, { ...off, ...company }, [])).toBe('Turned off by Larkfield');
  expect(sharingOff(row, on, projects as never)).toBe('Sharing is off for Lantern Cove');
  const second = { ...row, project: 'tides', additional: [{ project: 'lantern-cove' }] };
  expect(sharingOff(second as never, on, projects as never)).toContain('Lantern Cove');
  expect(sharingOff({ ...row, project: 'tides' }, on, projects as never)).toBeUndefined();
});

test('an end is told in days, then by its hour', () => {
  const now = Date.parse('2026-12-20T10:00:00.000Z');
  expect(until('2026-12-27T10:00:00.000Z', now)).toBe('in 7 days');
  // A share made a moment ago has all its days, not one less.
  expect(until('2026-12-27T09:59:20.000Z', now)).toBe('in 7 days');
  expect(until('2026-12-20T12:00:00.000Z', now)).toMatch(/^at \d/);
});

test('another session chosen while it is open is the one that is shared', async () => {
  const other = managedRow('bbbbbbbb') as ManagedRow;
  function Switching() {
    const [shown, setShown] = useState(row);
    return (
      <>
        <button type="button" data-testid="other" onClick={() => setShown(other)} />
        <ShareDialog row={shown} onChanged={() => {}} onClose={() => {}} />
      </>
    );
  }
  const { bridge, calls } = fakeBridge({
    'share list': () => envelope([]),
    'share store show': () =>
      envelope({ store: 'mesa', bucket: null, key: false, maxDays: 7, corsRule: null }),
    share: (args) => (args.includes('--yes') ? envelope({ id: ID, url: URL }) : preview()),
  });
  const byTestId = await renderWithMesa(<Switching />, bridge);
  await click(byTestId('other')[0]);
  await click(byTestId('share-submit')[0]);
  expect(calls.filter((args) => args.includes('--yes')).map((args) => args.at(-1))).toEqual([
    other.id,
  ]);
});

test('Share names the crew and confirms exactly the sessions previewed', async () => {
  let changed = false;
  const { byTestId, sent } = await dialog({
    make: () => {
      if (changed) return;
      changed = true;
      return failure('crew changed', 'usage', { reason: 'crew_changed' });
    },
    preview: () =>
      changed
        ? preview({
            expect: 'wicktest',
            crew: [
              {
                title: 'Wick',
                project: 'cove',
                repository: null,
                parent: 0,
                turns: 2,
                hasReport: true,
              },
            ],
          })
        : preview({
            crew: [
              {
                title: 'Wick',
                project: 'cove',
                repository: null,
                parent: 0,
                turns: 2,
                hasReport: true,
              },
              {
                title: 'Flame',
                project: 'lamp',
                repository: 'example.org/team/lamp',
                parent: 1,
                hasReport: false,
                turns: 1,
              },
            ],
            expect: 'wicktest,subcheck',
            maxTurns: 3,
          }),
  });
  const leaves = byTestId('share-leaves')[0]?.textContent;
  expect(leaves).toContain('Crew, 2 sessions');
  expect(leaves).toContain('Flame (example.org/team/lamp), 1 turn, reports to #1');
  expect(leaves).toContain('6 turns total');
  expect(sent()).toEqual([]);
  await click(byTestId('share-submit')[0]);
  expect(sent()[0]).toContain('--expect=wicktest,subcheck');
  expect(sent()).toHaveLength(1);
  expect(byTestId('share-leaves')[0]?.textContent).toContain('Wick (cove), 2 turns, latest report');
  expect(byTestId('share-leaves')[0]?.textContent).not.toContain('Flame');
  await click(byTestId('share-submit')[0]);
  expect(sent()[1]).toContain('--expect=wicktest');
});
