// @vitest-environment happy-dom
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, testItem } from '@/lib/testing';
import { named, showPanel } from '../panelTesting';

beforeEach(() => localStorage.clear());

test('links to one host are told apart by path and time, and read as one line of the activity', async () => {
  const urls = ['build/5f0c', 'build/91d4?tab=log'].map(
    (path) => `https://ci.example.test/${path}`,
  );
  const pull = 'https://github.com/lantern-cove/web/pull/1287';
  const item = testItem(14, 'High water', {
    group: 'findings',
    itemKind: 'finding',
    links: [...urls, pull].map((url) => ({
      url,
      kind: url === pull ? 'pull-request' : 'link',
    })),
  });
  const at = '2026-12-15T09:02:00.000Z';
  const activity = [
    { at, kind: 'added', by: 'person', to: 'ready' },
    ...urls.map((url) => ({ at, kind: 'link', url, link: 'link' })),
    { at, kind: 'gate', text: 'Wait?' },
    { at, kind: 'link', url: pull, link: 'pull-request' },
  ];
  await showPanel(
    { items: [item] },
    {
      'bots items show': () =>
        envelope({ ...item, bot: 'scout', dependencies: [], gates: [], activity }),
    },
  );
  await click(document.querySelector<HTMLElement>('[data-testid="item-row"]') ?? undefined);
  const rows = [...(named('Workers and links')?.querySelectorAll('a') ?? [])];
  expect(rows.map((row) => row.getAttribute('href'))).toEqual([...urls, pull]);
  expect(rows[0]?.textContent).toContain('ci.example.testbuild/5f0c');
  expect(rows[1]?.textContent).toContain('ci.example.testbuild/91d4?tab=log');
  expect(rows[2]?.textContent).toContain('web#1287');
  expect(rows[2]?.textContent).not.toContain('pull/');
  expect(rows[0]?.querySelector('time')?.dateTime).toBe(at);
  const lines = [...(named('Activity')?.querySelectorAll('li p:first-child') ?? [])];
  expect(lines.map((line) => line.textContent)).toEqual([
    'Added this item',
    'Linked 2 pages to this item',
    'Asked you about this item',
    'Linked web#1287 to this item',
  ]);
});
