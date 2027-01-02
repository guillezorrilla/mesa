// @vitest-environment happy-dom
import type { Bot } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, PROJECTS, testBotDetail } from '@/lib/testing';
import { settled } from '../../../botsFixture';
import { openPage, panel, scout, showPanel } from '../../panelTesting';

beforeEach(() => localStorage.clear());

const other = PROJECTS.find(({ name }) => name !== scout.project)?.name ?? '';
async function show(bot: Bot, widens: string[] = []) {
  const shown = await showPanel(
    { bot },
    {
      projects: () => envelope(PROJECTS),
      'bots show': () => envelope(testBotDetail(bot)),
      'bots set': (args) =>
        envelope({
          ...testBotDetail(bot),
          changes: [],
          widens,
          receipt: null,
          stopped: args.includes('onlyProjects') ? ['scout early'] : undefined,
        }),
    },
  );
  await openPage('Project');
  const saved = () =>
    shown
      .asked('bots set')
      .filter((args) => !args.includes('--check'))
      .map((args) => args.slice(2));
  return { ...shown, saved };
}
const only = () => document.getElementById('bot-only-projects') ?? undefined;

test('a bot gets other projects, and the page says what its switch does not do', async () => {
  const { saved } = await show(scout);
  expect(only()?.getAttribute('aria-checked')).toBe('false');
  expect(panel()?.textContent).toContain('It can still read other folders on this Mac');
  await click(document.getElementById(`bot-other-projects-${other}`) ?? undefined);
  await settled();
  await click(only());
  await settled();
  expect(saved()).toEqual([
    ['--', 'scout', 'otherProjects', other],
    ['--', 'scout', 'onlyProjects', 'true'],
  ]);
  expect(document.body.textContent).toContain('no longer run: scout early');
});

test('letting it out of its projects takes a yes', async () => {
  const kept = { ...scout, otherProjects: [other], onlyProjects: true };
  const { saved, byTestId } = await show(kept, ['onlyProjects']);
  await click(only());
  await settled();
  expect(byTestId('bot-widens')[0]?.textContent).toContain('may work in any project');
  expect(saved()).toEqual([]);
});
