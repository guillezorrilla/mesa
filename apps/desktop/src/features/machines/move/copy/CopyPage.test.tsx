// @vitest-environment happy-dom
import type { MachineMove } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import { button, click, envelope, failure } from '@/lib/testing';
import { moved, open, plan, stepsAt } from '../moveFixture';

beforeEach(() => localStorage.clear());

/** The steps of the copy page, each with its mark: a check, a spinner, a cross or none. */
const marks = () =>
  [...document.querySelectorAll('[data-testid="machine-dialog"] ul[aria-live] > li')].map((li) => {
    const svg = li.querySelector('svg')?.getAttribute('class') ?? '';
    const mark = ['check', 'loader', 'x'].find((name) => svg.includes(`lucide-${name}`)) ?? 'none';
    return `${li.querySelector('p')?.textContent?.replace(', done', '')}: ${mark}`;
  });
/** Waits until the last step has its check mark, and goes on. */
const arrives = async () => {
  await vi.waitFor(() => expect(document.body.textContent).toContain('Everything arrived'), 4000);
  await click(button('Continue'));
};
const tick = (label: string) =>
  click(
    [...document.querySelectorAll('label')]
      .find((each) => each.textContent?.startsWith(label))
      ?.querySelector<HTMLElement>('[role="checkbox"]') ?? undefined,
  );

test('everything goes in one press, and only a file that may hold keys waits for the person', async () => {
  let all: MachineMove[] = [];
  const { text, sent } = await open({
    'machines moves': () => envelope(all),
    'machines move': (args) => {
      if (args.includes('--yes')) all = [moved()];
      return envelope(plan);
    },
  });
  expect(text()).toContain('Everything on this Mac');
  expect(text()).toContain('2 of 2 projects, sessions, bots, automations and settings, notes');
  await click(button('Copy everything'));
  expect(text()).toContain('A file that may hold keys');
  expect(sent('--yes')).toEqual([]);
  await click(button('Leave it here'));
  expect(sent('--yes').map((call) => call.slice(3))).toEqual([
    ['--only=reef', '--only=cove', '--yes', '--', 'tide'],
  ]);
  expect(text()).not.toContain('Every copy was compared');
  await arrives();
  // No project has its code at a host here, so that page is skipped.
  expect(text()).toContain('Every copy was compared, and matches.');
  expect(text()).toContain('Not yet, I want to look first');
});

test('what is left out does not go, and a file goes only when the person says so', async () => {
  const { sent, text } = await open({ 'machines move': () => envelope(plan) });
  await click(button('Choose'));
  await tick('All projects');
  expect(text()).toContain('0 of 2 projects');
  await tick('reef');
  await tick('Bots, automations and settings');
  expect(text()).toContain('What you chose1 of 2 projects, sessions, notes');
  await click(button('Copy these'));
  await click(button('Copy it too'));
  expect(sent('--yes').map((call) => call.slice(3))).toEqual([
    ['--only=reef', '--without=settings', '--take=file:reef/.env', '--yes', '--', 'tide'],
  ]);
});

test('a machine without room says so, and nothing is copied', async () => {
  let fits = false;
  const { text, sent } = await open({
    'machines move': () => envelope({ ...plan, asks: [], fits }),
  });
  await click(button('Copy everything'));
  expect(text()).toContain('tide has no room for all of it.');
  expect(sent('--yes')).toEqual([]);
  fits = true;
  await click(button('Try again'));
  expect(sent('--yes')).toHaveLength(1);
});

test('a copy that breaks off says why at its step, and goes on with what was decided', async () => {
  let there = false;
  const { text, sent } = await open({
    'machines moves': () =>
      envelope([there ? moved() : moved({ state: 'copying', steps: stepsAt(2) })]),
    'machines move': (args) => {
      if (!args.includes('--yes')) return envelope(plan);
      if (sent('--yes').length < 2) return failure('tide does not answer');
      there = true;
      return envelope(plan);
    },
  });
  await click(button('Go on'));
  await click(button('Copy it too'));
  expect(text()).toContain('tide does not answer');
  await click(button('Try again'));
  expect(sent('--dry-run')).toHaveLength(1);
  expect(sent('--yes')[1]).toContain('--take=file:reef/.env');
  await arrives();
  expect(text()).toContain('tide has your work');
});

test('a copy that runs shows how far it is', async () => {
  const progress = { at: 'project:reef', done: 1_000_000, all: 2_000_000 };
  const { text } = await open({
    'machines moves': () => envelope([moved({ state: 'copying', progress, steps: stepsAt(2) })]),
  });
  expect(text()).toContain('1.0 MB of 2.0 MB');
  expect(marks()).toEqual([
    'Check what goes: check',
    'Copy your notes: check',
    'Copy your sessions: check',
    'Copy project reef: loader',
    'Copy bots, automations, settings and skills: none',
    'Compare every file: none',
  ]);
  await click(button('Close, and let it go on'));
  // It needs nobody, so nothing is asked, and it is said where to find it.
  expect(document.querySelector('[data-testid="machine-stop"]')).toBeNull();
  expect(document.querySelector('[data-testid="toast"]')?.textContent).toContain(
    'The copy to tide goes on. Find it in Settings, Machines',
  );
});

test('a check that was stopped copies nothing when it ends', async () => {
  let end = () => {};
  const { text, sent } = await open({
    'machines move': () =>
      new Promise((resolve) => {
        end = () => resolve(envelope({ ...plan, asks: [] }));
      }),
  });
  await click(button('Copy everything'));
  await click(button('Stop'));
  await act(async () => end());
  expect(sent('--yes')).toEqual([]);
  expect(text()).toContain('Bring your work');
});

test('each step is seen at work before it is done, also those that end between two looks', async () => {
  let steps = 0;
  let ended = false;
  const { text } = await open({
    'machines moves': () =>
      envelope([
        ended
          ? moved()
          : moved({
              state: 'copying',
              steps: stepsAt(steps),
              progress: { at: 'vault', done: 1, all: 2 },
            }),
      ]),
  });
  const seen = new Set<string>();
  const watch = new MutationObserver(() => {
    for (const mark of marks()) seen.add(mark);
  });
  watch.observe(document.body, { subtree: true, childList: true, attributes: true });
  steps = 3;
  await vi.waitFor(() => expect(marks()[4]).toContain('loader'), 4000);
  ended = true;
  await vi.waitFor(() => expect(text()).toContain('Everything arrived'), 4000);
  watch.disconnect();
  for (const title of ['Copy your sessions', 'Copy project reef', 'Compare every file']) {
    expect(seen).toContain(`${title}: loader`);
    expect(seen).toContain(`${title}: check`);
  }
  // It does not go on by itself.
  expect(button('Continue')).toBeTruthy();
  expect(text()).not.toContain('Where do you want to work');
});

test('the steps stay done while the copy ends its last work', async () => {
  let all: MachineMove[] = [];
  let end = () => {};
  await open({
    'machines moves': () => envelope(all),
    'machines move': (args) => {
      if (!args.includes('--yes')) return envelope({ ...plan, asks: [] });
      all = [moved({ state: 'copying', steps: stepsAt(4) })];
      return new Promise((resolve) => {
        end = () => resolve(envelope(plan));
      });
    },
  });
  await click(button('Copy everything'));
  await vi.waitFor(() => expect(marks().at(-1)).toContain('loader'), 4000);
  // It is in the journal as copied before the command ends.
  all = [moved()];
  await vi.waitFor(() => expect(marks().at(-1)).toContain('check'), 4000);
  expect(marks().every((mark) => mark.endsWith('check'))).toBe(true);
  await act(async () => end());
  await arrives();
});
