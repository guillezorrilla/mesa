// @vitest-environment happy-dom
import type { SessionModel } from '@mesa/core';
import { expect, test } from 'vitest';
import {
  choose,
  chooseModel,
  click,
  envelope,
  fakeBridge,
  fill,
  renderWithMesa,
} from '@/lib/testing';
import { WorkerDialog } from './WorkerDialog';

const render = (started: [string, SessionModel][]) =>
  renderWithMesa(
    <WorkerDialog
      sessionId="lead0001"
      project="lantern-cove"
      disabled={false}
      onStart={(task, how) => started.push([task, how])}
      onCancel={() => {}}
    />,
    fakeBridge().bridge,
  );

test('New worker passes the chosen model and effort, and neither when left at Default', async () => {
  const started: [string, SessionModel][] = [];
  const byTestId = await render(started);
  const options = (id: string) =>
    [...(byTestId(id)[0]?.querySelectorAll('option') ?? [])].map((o) => o.textContent);
  expect(options('worker-effort')).toEqual(['Default', 'Low', 'Medium', 'High']);

  await fill('worker-task', 'Rename tideTable');
  await click(byTestId('worker-submit')[0]);
  await chooseModel(document.getElementById('worker-model') ?? undefined, 'Sonnet 9.1');
  await choose(byTestId('worker-effort')[0], 'low');
  await click(byTestId('worker-submit')[0]);
  expect(started).toEqual([
    ['Rename tideTable', {}],
    ['Rename tideTable', { model: 'sonnet', effort: 'low' }],
  ]);
});

test('New worker offers the models of the agent its project runs on', async () => {
  const project = { name: 'lantern-cove', path: '/work/lantern-cove', agent: 'codex' };
  await renderWithMesa(
    <WorkerDialog
      sessionId="lead0001"
      project="lantern-cove"
      disabled={false}
      onStart={() => {}}
      onCancel={() => {}}
    />,
    fakeBridge({ projects: () => envelope([project]) }).bridge,
  );
  expect(document.getElementById('worker-model')?.textContent).toBe('Default (GPT-9-Tern)');
});
