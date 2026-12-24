// @vitest-environment happy-dom
import type { VaultCopy } from '@mesa/core';
import { expect, test } from 'vitest';
import { createClient } from '@/lib/client';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { button, click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { VaultCopyNote } from './VaultCopyNote';

const COPY: VaultCopy = {
  folder: '/Users/ada/Mesa vaults/tide (copy for reading)',
  at: '2026-12-23T10:00:00.000Z',
  head: 'a1',
  files: [],
  why: null,
};
const shown = async (over: Partial<VaultCopy>) => {
  const mac = fakeBridge({ 'machines vault sync': () => envelope(COPY) });
  let read = 0;
  const place = {
    ...THIS_MAC,
    mac: createClient(mac.bridge),
    refreshKnown: async () => void read++,
  };
  const byTestId = await renderWithMesa(
    <PlaceContext value={place}>
      <VaultCopyNote machine="tide" copy={{ ...COPY, ...over }} />
    </PlaceContext>,
    mac.bridge,
  );
  return { note: byTestId('vault-copy')[0], calls: mac.calls, reads: () => read };
};

test('the copy says where it is, that it is to read, and when it was in step', async () => {
  const { note } = await shown({});
  expect(note?.textContent).toContain('only for reading, is in /Users/ada/Mesa vaults/tide');
  expect(note?.textContent).toContain('last in step on');
  expect(note?.querySelector('[role="status"]')).toBeNull();
});

test('a copy that was changed names the files and says nothing was lost', async () => {
  const { note, calls, reads } = await shown({ files: ['Tide tables.md'] });
  expect(note?.querySelector('[role="status"]')?.textContent).toContain(
    'changed here: Tide tables.md. Nothing was written over.',
  );
  await click(button('Check again'));
  expect(calls).toEqual([['--json', 'machines', 'vault', 'sync', '--', 'tide']]);
  expect(reads()).toBe(1);
});
