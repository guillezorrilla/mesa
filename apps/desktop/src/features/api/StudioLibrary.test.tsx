// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test } from 'vitest';
import { click, deferred, envelope, fakeBridge, fill, radio, renderWithMesa } from '@/lib/testing';
import { StudioLibrary } from './StudioLibrary';
import { type Studio, useStudio } from './useStudio';

test('workspace roundtrip filters scoped history and opens the chosen attempt without resending', async () => {
  let sends = 0;
  const pending = deferred();
  const { bridge } = fakeBridge({
    'api send': () =>
      ++sends === 3
        ? pending.promise
        : envelope({ status: 199 + sends, elapsedMs: 10, bytes: 2, headers: [], body: '{}' }),
  });
  let s!: Studio;
  function Probe() {
    s = useStudio({ revision: 1, workspaces: [] });
    return (
      <StudioLibrary
        visible
        key={s.workspace.id}
        studio={s}
        create={() => {}}
        duplicate={() => {}}
      />
    );
  }
  await renderWithMesa(<Probe />, bridge);
  await act(async () => s.create('environment', 'Local'));
  const local = s.environment?.id ?? '';
  await act(async () => s.create('collection', 'Store'));
  await act(async () => s.create('request', 'List orders', 'Orders'));
  await act(async () => s.send());
  await act(async () => s.send());
  await act(async () => s.create('request', 'List shops'));
  await act(async () => {
    void s.send();
  });
  await click(radio('History'));
  expect(document.querySelector('aside li')).toBeNull();
  const filter = document.querySelector<HTMLInputElement>('[aria-label="Filter history"]');
  await fill(filter, '200');
  expect(document.querySelector('aside')?.textContent).not.toContain('201');
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('aside button')].find((el) =>
      el.textContent?.includes('200'),
    ),
  );
  expect(s.request?.name).toBe('List orders');
  expect(s.last?.response?.status).toBe(200);
  expect(sends).toBe(3);
  await act(async () =>
    pending.resolve(envelope({ status: 202, elapsedMs: 10, bytes: 2, headers: [], body: '{}' })),
  );
  expect(s.exchanges.recent[0]?.response?.status).toBe(202);
  expect(s.last?.response?.status).toBe(200);
  await fill(filter, '');
  await act(async () => s.activate(local));
  expect(document.body.textContent).toContain('No history');
  await act(async () => s.activate(''));
  expect(document.body.textContent).toContain('201');
  await act(async () => s.create('workspace', 'Other'));
  expect(s.exchanges.recent).toHaveLength(0);
});
