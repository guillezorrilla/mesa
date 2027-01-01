// @vitest-environment happy-dom
import type { CompanyNote, NoteProposalLook, VaultInventory, VaultSearch } from '@mesa/core';
import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { click, envelope, failure, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { VaultScreen } from '../VaultScreen';

const PATH = 'org:wiki/refund-limits.md';
const listed = {
  path: 'wiki/refunds.md',
  kind: 'markdown',
  category: 'wiki',
  size: 10,
  modified: '2026-12-01T12:00:00.000Z',
} as const;
const INVENTORY: VaultInventory = { vault: '/h/vault', total: 1, items: [listed] };
const FOUND: VaultSearch = {
  leftOut: 0,
  total: 2,
  truncated: false,
  items: [
    { path: listed.path, kind: 'markdown', title: 'refunds', matches: [] },
    {
      path: PATH,
      kind: 'markdown',
      title: 'refund-limits',
      company: 'Lantern Cove',
      matches: [{ line: 3, text: 'A refund over 50 needs a yes.' }],
    },
  ],
};
const NOTE: CompanyNote = {
  ...listed,
  path: PATH,
  company: 'Lantern Cove',
  changed: { by: 'Mira', at: '2026-12-14T12:00:00.000Z' },
  backlinks: [],
  preview: 'markdown',
  frontmatter: {},
  body: 'A refund over 50 needs a yes.\n',
  links: [],
};
const look = (over: Partial<NoteProposalLook>): NoteProposalLook => ({
  path: PATH,
  company: 'Lantern Cove',
  new: false,
  text: NOTE.body,
  files: [],
  id: 'seen-0',
  ...over,
});
const changed = (text: string): NoteProposalLook['files'] => [
  {
    path: 'vault/wiki/refund-limits.md',
    kind: 'changed',
    program: false,
    wasProgram: false,
    rows: [{ kind: 'add', hidden: false, text }],
  },
];
const button = (name: string) =>
  [...document.querySelectorAll('button')].find((node) => node.textContent?.includes(name));
const settled = () => act(() => vi.advanceTimersByTimeAsync(260));
/** The day after the note changed: how a date reads depends on the year it is read in. */
const TODAY = new Date('2026-12-15T12:00:00.000Z');
beforeEach(() => void vi.useFakeTimers({ now: TODAY }));
afterEach(() => void vi.useRealTimers());
const text = () => document.body.textContent ?? '';
const answers = {
  'vault list': () => envelope(INVENTORY),
  'vault search': () => envelope(FOUND),
  'library status': () => envelope({ joined: true, name: 'Lantern Cove' }),
};
const LINK = 'https://github.com/lantern-cove/library/pull/12';

test('a company note changed in another year says which', async () => {
  vi.setSystemTime(new Date('2027-01-15T12:00:00.000Z'));
  const { bridge } = fakeBridge({ ...answers, 'vault read': () => envelope(NOTE) });
  const byTestId = await renderWithMesa(<VaultScreen query="refund" />, bridge);
  await click(byTestId('vault-result')[1]);
  expect(byTestId('company-note')[0]?.textContent).toContain(
    'Last changed December 14, 2026 by Mira.',
  );
});

test('a company note is marked in the results, opens with who changed it, and is changed by a proposal', async () => {
  const { bridge, calls } = fakeBridge({
    ...answers,
    'vault read': () => envelope(NOTE),
    'library propose-note': (args) => {
      if (!args.includes('--check')) return envelope({ number: 12, url: LINK });
      const given = args.find((arg) => arg.startsWith('--text='))?.slice(7);
      return envelope(
        given ? look({ text: given, files: changed(given), id: 'seen-1' }) : look({}),
      );
    },
  });
  const byTestId = await renderWithMesa(<VaultScreen query="refund" />, bridge);
  const [own, theirs] = byTestId('vault-result');
  expect(own?.querySelector('[data-testid="company-badge"]')).toBeNull();
  expect(theirs?.textContent).toContain('Lantern Cove');
  expect(theirs?.textContent).not.toContain('org:');
  await click(theirs);
  expect(calls).toContainEqual(['--json', 'vault', 'read', '--', PATH]);
  const note = byTestId('company-note')[0]?.textContent;
  expect(note).toContain('From Lantern Cove. You and your agents can read it.');
  expect(note).toContain('Last changed December 14 by Mira.');
  expect(button('Open in Obsidian')?.closest('[data-testid="company-note"]')).toBeFalsy();

  await click(button('Change'));
  await settled();
  expect(text()).toContain('Nothing yet. Change the text above.');
  expect(document.getElementById('propose-note-to')).toBeNull();
  await fill(document.getElementById('propose-note-text') as HTMLTextAreaElement, 'Over 80.');
  await fill(document.getElementById('propose-note-why') as HTMLTextAreaElement, 'New limit.');
  // Not before the change with that text was shown.
  expect((button('Open the pull request') as HTMLButtonElement).disabled).toBe(true);
  await settled();
  expect(text()).toContain('Put in: Over 80.');
  await click(button('Open the pull request'));
  expect(calls.at(-1)?.slice(1)).toEqual([
    'library',
    'propose-note',
    '--text=Over 80.',
    '--seen=seen-1',
    '--why=New limit.',
    '--',
    PATH,
  ]);
  expect(text()).toContain('Pull request 12 is open');
});

test('a person proposes their own note, and is told when the company has one in its place', async () => {
  const { bridge, calls } = fakeBridge({
    ...answers,
    'vault read': () =>
      envelope({ ...NOTE, ...listed, company: undefined, uri: 'obsidian://open?vault=vault' }),
    'library propose-note': (args) =>
      envelope(
        args.some((arg) => arg.startsWith('--to='))
          ? look({ files: changed('Mine') })
          : look({ path: 'org:wiki/refunds.md', new: true, files: changed('Mine') }),
      ),
  });
  await renderWithMesa(<VaultScreen path={listed.path} />, bridge);
  await click(button('Propose to Lantern Cove'));
  await settled();
  const place = document.getElementById('propose-note-to') as HTMLInputElement;
  expect(place.value).toBe('wiki/refunds.md');
  expect(text()).not.toContain('has a note there already');
  await fill(place, 'wiki/refund-limits.md');
  await settled();
  expect(calls.at(-1)).toContain('--to=wiki/refund-limits.md');
  expect(text()).toContain('Lantern Cove has a note there already.');
});

test('outside a company library nothing offers to propose, and a note that is gone says so', async () => {
  const { bridge } = fakeBridge({
    ...answers,
    'library status': () => envelope({ joined: false }),
    'vault read': () => failure('no item at org:wiki/refund-limits.md', 'not_found'),
  });
  const byTestId = await renderWithMesa(<VaultScreen path={PATH} />, bridge);
  expect(byTestId('company-note')[0]?.textContent).toContain('could not be read');
  expect(button('Propose')).toBeUndefined();
  expect(button('Change')).toBeUndefined();
});
