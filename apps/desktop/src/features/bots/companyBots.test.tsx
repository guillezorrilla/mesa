// @vitest-environment happy-dom
import type { BotImprovements, BotProposalLook, CompanyBotLook, CompanyBots } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, fakeBridge, fill, renderWithMesa, testBot } from '@/lib/testing';
import { envelope, failure } from '@/lib/testing/replies';
import { button, named, settled, show } from './botsFixture';
import { ImprovementCard } from './panel/home/needs/ImprovementCard';
import { ProposeBotDialog } from './share/ProposeBotDialog';
import type { Bots } from './useBots';

beforeEach(() => localStorage.clear());

const shelf: CompanyBots = {
  company: 'Lantern Cove',
  sent: [],
  bots: [
    {
      name: 'tide-watch',
      suggested: true,
      purpose: 'Says when the tide is too low',
      wakes: [{ name: 'Morning check', when: 'Weekdays at 9:00 AM' }],
      skills: ['tide-check'],
      avatar: 'fox-blue',
      installed: [],
    },
    {
      name: 'gull',
      suggested: false,
      purpose: 'Counts gulls',
      avatar: 'owl-red',
      installed: ['g'],
    },
  ],
};
const look: CompanyBotLook = {
  name: 'tide-watch',
  company: 'Lantern Cove',
  wakes: shelf.bots[0]?.wakes,
  contents: {
    name: 'tide-watch',
    purpose: 'Says when the tide is too low',
    goals: [],
    rules: [{ name: 'Morning check', prompt: 'Read the tide table' }],
    checkIns: {},
    agent: 'claude',
    model: 'opus',
    skills: ['tide-check'],
    lessons: ['Feet, not metres'],
  },
  skipped: ['budget: this Mesa does not know it'],
  refused: null,
  id: 'read-1',
};
const text = () => document.body.textContent ?? '';

test('the bots of the company are in New bot, and one is installed as exactly what was read', async () => {
  let changed = false;
  let bare = false;
  const { byTestId, asked, views } = await show([testBot('scout')], [], {
    'library bots': () => envelope(shelf),
    'library bot': () =>
      bare
        ? envelope({
            ...look,
            contents: { name: 'gull', purpose: 'Counts gulls', agent: 'claude' },
          })
        : envelope(changed ? { ...look, id: 'read-2' } : look),
    'library install': (args) =>
      args.includes('--seen=read-2')
        ? envelope({ ...testBot('tide-watch'), skipped: [], receipt: null })
        : failure('read the whole of it first', 'usage'),
  });
  await click(named('New bot'));
  await settled();
  await click(byTestId('new-bot-start').find((each) => each.dataset.start === 'company'));
  expect(byTestId('company-bot').map((row) => row.textContent)).toEqual([
    'Tide watchSuggestedSays when the tide is too low Weekdays at 9:00 AM Needs tide-checkLook at it',
    'GullHere as GCounts gulls Works when you ask itLook at it',
  ]);
  const create = () => byTestId('new-bot-create')[0] as HTMLButtonElement;
  expect(create().disabled).toBe(true);
  // A file written by hand leaves out what it has none of.
  bare = true;
  await click(named('Look at Gull'));
  await settled();
  expect(named('What is in the file')?.textContent).toContain('GoalsNone');
  bare = false;
  await click(button('All bots of Lantern Cove'));
  await click(named('Look at Tide watch'));
  await settled();
  expect(text()).toContain('Morning check (Weekdays at 9:00 AM): Read the tide table');
  expect(text()).toContain('budget: this Mesa does not know it');
  // The library's text changed after it was read: it is shown again before a second try.
  changed = true;
  await click(create());
  await settled();
  expect(byTestId('new-bot-dialog')).toHaveLength(1);
  await click(create());
  expect(asked('library install').at(-1)).toEqual([
    '--json',
    'library',
    'install',
    '--seen=read-2',
    '--name=tide-watch',
    '--project=lantern-cove',
    '--',
    'tide-watch',
  ]);
  expect(views).toEqual([{ kind: 'session', id: 'cccccccc' }]);
});

test('without a company library New bot says nothing of one', async () => {
  const { byTestId } = await show([testBot('scout')]);
  await click(named('New bot'));
  await settled();
  expect(byTestId('new-bot-start').map((each) => each.dataset.start)).not.toContain('company');
});

const friday = {
  id: 'c1',
  part: 'rule:Friday summary',
  title: 'When Friday summary runs',
  yours: null,
  theirs: 'Fridays at 4:00 PM',
  asks: 'Sum up the week',
  known: true,
};
const news: BotImprovements = {
  bot: 'tide-watch',
  item: 'tide-watch',
  company: 'Lantern Cove',
  gone: false,
  problem: null,
  version: {
    number: 3,
    commit: 'b'.repeat(40),
    title: 'Improve it',
    author: 'ada',
    approver: 'cy',
    url: null,
  },
  at: new Date().toISOString(),
  changed: ['What it is for'],
  kept: [
    {
      ...friday,
      id: 'k1',
      part: 'rule:Morning check',
      title: 'When Morning check runs',
      yours: 'Weekdays at 8:30 AM',
      theirs: 'Weekdays at 9:00 AM',
      asks: null,
    },
  ],
  waits: [
    friday,
    { ...friday, id: 'c2', part: 'other:budget', title: 'budget', theirs: '50', known: false },
  ],
};

async function card(of: BotImprovements) {
  const { bridge, calls } = fakeBridge({
    'library accept': () => envelope({ bot: 'tide-watch', part: 'rule:Friday summary', on: false }),
    'library leave-out': () => envelope({ bot: 'tide-watch', left: [] }),
  });
  await renderWithMesa(<ImprovementCard news={of} onDone={async () => {}} />, bridge);
  return () => calls.at(-1)?.slice(1);
}

test('an improvement says what changed, what was kept, and asks a yes for each thing that runs more', async () => {
  const last = await card(news);
  // A row until it is opened.
  expect(named('Changed by itself')).toBeUndefined();
  await click(button('Review'));
  expect(text()).toContain('From ada, approved by cy, today');
  expect(named('Changed by itself')?.textContent).toContain('What it is for');
  expect(named('Yours, kept')?.textContent).toContain('Weekdays at 8:30 AM');
  expect(text()).toContain('A new rule: Friday summary (Fridays at 4:00 PM)');
  expect(text()).toContain('Sum up the week');
  // What this Mesa does not know can only be left out.
  expect(named('No, leave it out: budget')).toBeDefined();
  expect(button('Add budget')).toBeUndefined();
  expect(button('Done')).toBeUndefined();
  await click(button('Add Friday summary'));
  expect(last()).toEqual(['library', 'accept', '--', 'tide-watch', 'c1']);
  expect(text()).toContain('switched off');
  await click(named('No, leave it out: When Friday summary runs'));
  expect(last()).toEqual(['library', 'leave-out', '--', 'tide-watch', 'c1']);
  await click(named('Use theirs: When Morning check runs'));
  expect(last()).toEqual(['library', 'accept', '--', 'tide-watch', 'k1']);
});

test('a bot taken out of the library stays, and says so once', async () => {
  const last = await card({ ...news, gone: true, version: null, changed: [], kept: [], waits: [] });
  expect(text()).toContain('Lantern Cove took this bot out of its library');
  expect(text()).toContain('is yours from now on');
  await click(button('Done'));
  expect(last()).toEqual(['library', 'leave-out', '--', 'tide-watch']);
});

test('a bot is proposed with only what is ticked, as exactly the file that was read', async () => {
  const proposal: BotProposalLook = {
    bot: 'scout',
    item: 'scout',
    company: 'Lantern Cove',
    new: true,
    parts: [
      { part: 'rule:gale', title: 'When gale runs', newer: false, yours: 'Daily', theirs: null },
    ],
    lessons: [],
    files: [
      {
        path: 'bots/scout.json',
        kind: 'new',
        program: false,
        wasProgram: false,
        rows: [{ kind: 'add', hidden: false, text: '"name": "scout"' }],
      },
    ],
    id: 'seen-1',
  };
  const { bridge, calls } = fakeBridge({
    'bots show': () => envelope({ ...testBot('scout'), memory: ['2026-12-01: West wind first'] }),
    'library propose-bot': (args) =>
      envelope(
        args.includes('--check')
          ? proposal
          : { number: 12, url: 'https://github.com/lantern-cove/library/pull/12' },
      ),
  });
  const bots = { closeDialog: () => {} } as unknown as Bots;
  await renderWithMesa(<ProposeBotDialog bots={bots} bot={testBot('scout')} />, bridge);
  await settled();
  const ticks = [...document.querySelectorAll<HTMLElement>('[role="checkbox"]')];
  expect(ticks.map((tick) => tick.getAttribute('aria-checked'))).toEqual(['false', 'false']);
  expect(text()).toContain('Put in: "name": "scout"');
  for (const tick of ticks) await click(tick);
  await fill(document.getElementById('propose-bot-why') as HTMLTextAreaElement, 'It helps.');
  const send = button('Open the pull request') as HTMLButtonElement;
  // Not before the file with those picks was shown.
  expect(send.disabled).toBe(true);
  await settled();
  await click(send);
  expect(calls.at(-1)?.slice(1)).toEqual([
    'library',
    'propose-bot',
    '--parts=rule:gale',
    '--lessons=West wind first',
    '--seen=seen-1',
    '--why=It helps.',
    '--',
    'scout',
  ]);
  expect(text()).toContain('Pull request 12 is open');
});
