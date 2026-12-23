// @vitest-environment happy-dom
import type { VaultInventory, VaultTidy } from '@mesa/core';
import { expect, test } from 'vitest';
import { click, envelope, failure, fakeBridge, renderWithMesa } from '@/lib/testing';
import { VaultScreen } from '../VaultScreen';

const item = (path: string): VaultInventory['items'][number] => ({
  path,
  kind: 'markdown',
  category: 'wiki',
  size: 20,
  modified: '2026-09-24T12:00:00.000Z',
});
const OLD = 'wiki/decisions/feed-hourly.md';
const NEW = 'wiki/decisions/feed-daily.md';
const TWIN = 'wiki/notes/tides-again.md';
const inventory: VaultInventory = {
  vault: '/h/vault',
  total: 4,
  items: [NEW, OLD, TWIN, 'wiki/notes/tides.md'].map(item),
};
const found: VaultTidy = {
  vault: '/h/vault',
  total: 2,
  items: [
    { path: OLD, reason: 'superseded', keep: NEW, hash: 'aaa111' },
    { path: TWIN, reason: 'duplicate', keep: 'wiki/notes/tides.md', hash: 'bbb222' },
  ],
};
const nothing: VaultTidy = { vault: '/h/vault', total: 0, items: [] };

const read = (args: readonly string[]) =>
  envelope({
    ...item(String(args.at(-1))),
    preview: 'markdown',
    frontmatter: {},
    body: '# Tides\n',
    links: [],
    backlinks: [],
    uri: 'obsidian://open',
  });

test('tidy up lists notes with why, picks none itself, archives the picked ones and undoes it', async () => {
  let archived = false;
  const to = `archive/${OLD}`;
  const { bridge, calls } = fakeBridge({
    'vault list': () => envelope(inventory),
    'vault read': read,
    'vault tidy': () => envelope(archived ? nothing : found),
    'vault archive': () => {
      archived = true;
      return envelope({ changed: true, notes: [{ from: OLD, to }], receipt: null });
    },
    'vault restore': () => {
      archived = false;
      return envelope({ changed: true, notes: [{ from: to, to: OLD }], receipt: null });
    },
  });
  const byTestId = await renderWithMesa(<VaultScreen />, bridge);
  const byId = (id: string) => byTestId(id)[0];
  const text = () => byId('vault-tidy-panel')?.textContent;
  expect(calls.some((argv) => argv.includes('tidy'))).toBe(false);

  await click(byId('vault-tidy-look'));
  expect(byTestId('vault-tidy-item').map((row) => row.textContent)).toEqual([
    `${OLD}Replaced by a newer decision: ${NEW}`,
    `${TWIN}Says much the same as a newer note: wiki/notes/tides.md`,
  ]);
  const boxes = () => byTestId('vault-tidy-item').map((row) => row.querySelector('button'));
  expect(boxes().map((box) => box?.getAttribute('aria-checked'))).toEqual(['false', 'false']);
  expect((byId('vault-tidy-archive') as HTMLButtonElement).disabled).toBe(true);

  await click(byId('vault-tidy-open'));
  expect(calls).toContainEqual(['--json', 'vault', 'read', '--', OLD]);

  await click(boxes()[0] ?? undefined);
  const lists = () => calls.filter((argv) => argv[1] === 'vault' && argv[2] === 'list').length;
  const before = lists();
  await click(byId('vault-tidy-archive'));
  expect(calls).toContainEqual(['--json', 'vault', 'archive', '--', `${OLD}@aaa111`]);
  expect(lists()).toBe(before + 1);
  expect(text()).toContain('Archived 1 note.');
  expect(text()).toContain('Nothing to tidy up.');

  await click(byId('vault-tidy-undo'));
  expect(calls).toContainEqual(['--json', 'vault', 'restore', '--', to]);
  expect(text()).toContain('Put back 1 note.');
  expect(byTestId('vault-tidy-item')).toHaveLength(2);
  expect(byTestId('vault-tidy-undo')).toEqual([]);
});

test('a refused archive says why and keeps the list', async () => {
  const { bridge } = fakeBridge({
    'vault list': () => envelope(inventory),
    'vault tidy': () => envelope(found),
    'vault archive': () => failure(`${OLD} changed since it was listed: look at it again`),
  });
  const byTestId = await renderWithMesa(<VaultScreen />, bridge);
  await click(byTestId('vault-tidy-look')[0]);
  await click(byTestId('vault-tidy-item')[0]?.querySelector('button') ?? undefined);
  await click(byTestId('vault-tidy-archive')[0]);
  expect(byTestId('vault-tidy-panel')[0]?.querySelector('[role=alert]')?.textContent).toContain(
    'changed since it was listed',
  );
  expect(byTestId('vault-tidy-item')).toHaveLength(2);
});
