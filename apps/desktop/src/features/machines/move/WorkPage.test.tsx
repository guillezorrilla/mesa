// @vitest-environment happy-dom
import { beforeEach, expect, test } from 'vitest';
import { button, click, envelope, failure } from '@/lib/testing';
import { done, moved, open, plan, setup } from './moveFixture';
import { idOf } from './moveText';

beforeEach(() => localStorage.clear());

test('what stays and what is good to know can be read before anything is copied', async () => {
  const { text, sent } = await open({ 'machines move': () => envelope(plan) });
  await click(button('See what stays here, and what is good to know'));
  expect(text()).toContain('A GitHub token is in its chat.');
  expect(text()).toContain(
    'It has not ended. Stop it, or dismiss it if its terminal is gone, then copy again.',
  );
  expect(text()).toContain('Nothing there is written over.');
  expect(text()).toContain('To connect again on tide: Codex.');
  expect(text()).toContain('Mesa asks you before it copies this.');
  expect(sent('--yes')).toEqual([]);
});

test('starting empty makes a vault there, copies nothing and opens the machine', async () => {
  const { sent, show } = await open({ 'machines vault new': () => envelope({ vault: '/v' }) });
  await click(button('Start empty'));
  expect(sent('new')).toHaveLength(1);
  expect(sent('move')).toEqual([]);
  expect(show).toHaveBeenCalledWith('tide');
});

test('a machine that Mesa is not on goes on connecting first', async () => {
  const { text } = await open({
    'machines setup': () => envelope({ ...setup, steps: [{ ...done('mesa'), state: 'todo' }] }),
    'machines connect': () =>
      envelope({ name: 'tide', to: 'tide', at: 'reach', why: 'no-answer', message: 'No answer.' }),
  });
  expect(button('Copy everything')).toBeUndefined();
  await click(button('Go on connecting'));
  expect(text()).toContain('Connecting tide');
});

test('the machine opens only once this Mac went over to it', async () => {
  let ok = false;
  const { show } = await open({
    'machines moves': () => envelope([moved()]),
    'machines moves use': () =>
      ok
        ? envelope({ machine: 'tide', bots: ['scout'], automations: [], failed: [] })
        : failure('The bots could not be paused'),
  });
  const use = () =>
    click(
      [...document.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Use tide')),
    );
  await use();
  expect(show).not.toHaveBeenCalled();
  expect(document.body.textContent).toContain('The bots could not be paused');
  ok = true;
  await use();
  expect(show).toHaveBeenCalledWith('tide');
});

test('without a signed-in agent, going over ends at the agents and not at an empty screen', async () => {
  let used = false;
  const { text, show } = await open({
    'machines setup': () =>
      envelope({ ...setup, steps: setup.steps.filter(({ id }) => id !== 'claude') }),
    'machines moves': () => envelope([moved({ used })]),
    'machines moves use': () => {
      used = true;
      return envelope({ machine: 'tide', bots: [], automations: [], failed: [] });
    },
  });
  await click(
    [...document.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Use tide')),
  );
  expect(show).not.toHaveBeenCalled();
  expect(text()).toContain('Sign in to an agent, and your sessions can go on.');
  expect(button('Copy everything')).toBeUndefined();
});

test('undo asks first, and says what stays there', async () => {
  const { text, sent } = await open(
    {
      'machines moves': () => envelope([moved()]),
      'machines moves undo': () =>
        envelope({
          move: 'm1',
          removed: 3,
          stays: [{ key: 'project:reef', title: 'reef', why: 'new.txt is new there' }],
          paused: { bots: ['scout'], automations: [] },
        }),
    },
    { view: 'undo', name: 'tide' },
  );
  expect(sent('undo')).toEqual([]);
  await click(button('Remove the copy'));
  expect(text()).toContain('Not everything was removed');
  expect(text()).toContain('New.txt is new there');
  expect(text()).toContain('Still paused on this Mac: scout.');
});

test('an undo that was cut off is done again before anything else', async () => {
  const { text, sent } = await open({
    'machines moves': () => envelope([moved({ undoing: true })]),
    'machines moves undo': () => failure('tide does not answer'),
  });
  expect(text()).toContain('Undoing the copy to tide stopped');
  expect(text()).not.toContain('Use tide');
  await click(button('Undo the copy'));
  await click(button('Remove the copy'));
  expect(sent('undo')).toHaveLength(1);
  expect(text()).toContain('tide does not answer');
});

test('a copy that could not be looked up is not taken for none', async () => {
  let there = false;
  const { text } = await open({
    'machines moves': () => {
      if (!there) throw new Error('no envelope');
      return envelope([moved()]);
    },
  });
  expect(text()).toContain('Mesa on this Mac did not answer.');
  expect(button('Copy everything')).toBeUndefined();
  there = true;
  await click(button('Check again'));
  expect(text()).toContain('tide has your work');
});

test('two things that are asked about never share a tick', () => {
  const keys = ['file:my app/.env', 'file:my_app/.env', 'file:my-app/.env', 'file:my_20_app/.env'];
  expect(new Set(keys.map(idOf)).size).toBe(keys.length);
});

const signedOut = {
  machine: 'tide',
  terminal: 'ssh -t tide-pool',
  hosts: [
    {
      id: 'github',
      name: 'GitHub',
      host: 'github.com',
      state: 'not-signed-in',
      account: null,
      accounts: [],
      extra: null,
      installed: true,
      terms: [],
      manage: 'https://example.com',
      command: 'gh auth login',
      install: 'apt-get install gh',
      projects: [],
    },
  ],
  identity: { name: 'Ada', email: 'ada@example.com' },
  identityHere: { name: null, email: null },
  waits: [],
};

test('coming back opens what is not finished, and the menu goes on to where to work', async () => {
  const answers = {
    'machines moves': () => envelope([moved()]),
    'machines code': () => envelope(signedOut),
  };
  const back = await open(answers);
  expect(back.text()).toContain('Connect your code');
  await click(button('Skip for now'));
  expect(back.text()).toContain('Where do you want to work from now on?');
});

test('Connect your code from the menu goes on to where to work while the copy is not in use', async () => {
  const { text } = await open(
    { 'machines moves': () => envelope([moved()]), 'machines code': () => envelope(signedOut) },
    { view: 'code', name: 'tide' },
  );
  await click(button('Skip for now'));
  expect(text()).toContain('Where do you want to work from now on?');
});
