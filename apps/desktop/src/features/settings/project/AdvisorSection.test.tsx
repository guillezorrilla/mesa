// @vitest-environment happy-dom
import type { ProjectRow } from '@mesa/core';
import { expect, test } from 'vitest';
import { BotsContext, useBots } from '@/features/bots/useBots';
import { choose, envelope, fakeBridge, PROJECTS, renderWithMesa, testBot } from '@/lib/testing';
import { type Settings, SettingsContext } from '../useSettings';
import { AdvisorSection } from './AdvisorSection';

async function show(advisor?: ProjectRow['overrides']['advisor'], bots = [testBot('scout')]) {
  const saved: unknown[][] = [];
  const project = { ...(PROJECTS[0] as ProjectRow), overrides: { advisor } };
  const { bridge } = fakeBridge({ 'bots list': () => envelope(bots) });
  function Screen() {
    return (
      <BotsContext value={useBots({ sessions: [], navigateLatest: () => {} })}>
        <SettingsContext value={{ acting: false } as Settings}>
          <AdvisorSection
            project={project}
            disabled={false}
            onSave={(...change) => void saved.push(change)}
          />
        </SettingsContext>
      </BotsContext>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  const field = document.getElementById('project-advisor-name') as HTMLSelectElement;
  return { byTestId, field, saved };
}

test('a project gets an advisor, what it checks, and none again', async () => {
  const sage = testBot('sage', { advisorLines: 400 });
  const { byTestId, field, saved } = await show({ name: 'sage' }, [sage]);
  expect(field.value).toBe('sage');
  await choose(byTestId('advisor-checks')[0], 'plan');
  await choose(field, '');
  expect(saved).toEqual([
    ['advisor.checks', ['plan']],
    ['advisor.name', undefined],
  ]);
});

test('with no advisor there is none to pick, and one that is gone still shows', async () => {
  expect((await show()).field.disabled).toBe(true);
  document.body.innerHTML = '';
  const { field } = await show({ name: 'sage' });
  expect([field.disabled, field.value]).toEqual([false, 'sage']);
});

test("with none of its own, it says which advisor advises it by that advisor's Advises", async () => {
  const project = (PROJECTS[0] as ProjectRow).name;
  const sage = testBot('sage', { advisorLines: 400, advises: ['all'], advising: [project] });
  const { field } = await show(undefined, [sage]);
  expect(field.value).toBe('');
  expect(field.selectedOptions[0]?.textContent).toBe('Sage, by its Advises');
  expect(document.body.textContent).toContain('Sage advises them, by its Advises setting.');
});
