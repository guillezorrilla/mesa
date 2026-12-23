// @vitest-environment happy-dom
import type { TreeRow } from '@mesa/core';
import { expect, test } from 'vitest';
import { BotsContext, useBots } from '@/features/bots/useBots';
import { click, envelope, fakeBridge, managedRow, renderWithMesa, testBot } from '@/lib/testing';
import { AdvisorWait } from './AdvisorWait';

const sage = testBot('sage', { advisorLines: 400 });
const plan = {
  id: 'a1',
  advisor: 'sage',
  kind: 'plan',
  project: 'lantern-cove',
  text: 'Round the heights',
  state: 'waiting',
  author: { session: 'eeeeeeee', agent: 'claude' },
  at: '2026-12-15T09:00:00.000Z',
};

async function show(row: TreeRow) {
  const { bridge, calls } = fakeBridge({
    'bots list': () => envelope([sage, testBot('scout', { advisor: 'sage' })]),
    'advisor log': () => envelope([plan]),
    'advisor answer': () => envelope({ ...plan, state: 'go' }),
  });
  function Screen() {
    return (
      <BotsContext value={useBots({ sessions: [row], navigateLatest: () => {} })}>
        <AdvisorWait row={row} />
      </BotsContext>
    );
  }
  return { byTestId: await renderWithMesa(<Screen />, bridge), calls };
}

test("a session whose plan waits says so, and takes the person's go", async () => {
  const { byTestId, calls } = await show(
    managedRow('eeeeeeee', { advisor: { from: 'project', id: sage.id } }),
  );
  const line = byTestId('advisor-wait')[0];
  expect(line?.textContent).toContain('Waits for a go for its plan from Sage');
  await click(line?.querySelector('button') ?? undefined);
  expect(calls).toContainEqual(['--json', 'advisor', 'answer', '--', 'a1', 'go']);
});

test("a bot's session has its bot's advisor, unless it was started with none", async () => {
  expect(
    (await show(managedRow('eeeeeeee', { bot: 'scout' }))).byTestId('advisor-wait'),
  ).toHaveLength(1);
  document.body.innerHTML = '';
  const none = managedRow('eeeeeeee', { bot: 'scout', advisor: { from: 'session' } });
  expect((await show(none)).byTestId('advisor-wait')).toHaveLength(0);
});
