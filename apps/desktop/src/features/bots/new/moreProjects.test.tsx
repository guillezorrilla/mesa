// @vitest-environment happy-dom
import { beforeEach, expect, test } from 'vitest';
import { click, fill, PROJECTS, pick, testBot } from '@/lib/testing';
import { envelope } from '@/lib/testing/replies';
import { button, named, settled, show } from '../botsFixture';

beforeEach(() => localStorage.clear());

const [main, other] = PROJECTS.map(({ name }) => name) as [string, string];

test('a bot made for several projects gets them, and the dialog says it is kept to them', async () => {
  const made = { ...testBot('tide'), receipt: null };
  const { asked } = await show(
    [],
    [],
    {
      projects: () => envelope(PROJECTS),
      'bots templates': () => envelope({ templates: [], broken: [] }),
      'bots create': () => envelope(made),
    },
    undefined,
    main,
  );
  await click(named('New bot'));
  await settled();
  await click(button('Add other projects'));
  await click(document.getElementById(`new-bot-others-${other}`) ?? undefined);
  expect(document.body.textContent).toContain('Mesa keeps it to these projects');
  await fill('new-bot-goal', 'Keep the tide tables right');
  await click(button('Create bot'));
  await settled();
  expect(asked('bots create')[0]).toContain(`--other-projects=${other}`);
});

test('a bot like another goes to its own projects', async () => {
  const { asked } = await show([testBot('scout')], [], {
    projects: () => envelope(PROJECTS),
    'bots create': () => envelope({ ...testBot('wren'), skipped: [], receipt: null }),
  });
  await click(named('More actions for Scout'));
  await click(button('New bot like this one'));
  await fill('like-bot-name', 'Wren');
  await pick(document.getElementById('like-bot-project'), main);
  await click(button('Create bot'));
  await settled();
  expect(asked('bots create')[0]?.slice(1)).toEqual([
    'bots',
    'create',
    '--like=scout',
    `--project=${main}`,
    '--',
    'wren',
  ]);
});
