// @vitest-environment happy-dom
import { act, type ComponentProps, useState } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { click, deferred, envelope, fakeBridge, fill, pick, renderWithMesa } from '@/lib/testing';
import { ModelField } from './ModelField';
import type { RunsWith } from './modelItems';

beforeEach(() => localStorage.clear());

async function show(
  value: RunsWith,
  props: Partial<ComponentProps<typeof ModelField>> = {},
  answers: Parameters<typeof fakeBridge>[0] = {},
) {
  const picked: RunsWith[] = [];
  function Field() {
    const [now, setNow] = useState(value);
    const change = (next: RunsWith) => {
      picked.push(next);
      setNow(next);
    };
    return <ModelField framed id="runs" label="Agent" {...props} value={now} onChange={change} />;
  }
  await renderWithMesa(<Field />, fakeBridge(answers).bridge);
  return picked;
}
const trigger = () => document.getElementById('runs') ?? undefined;
const rows = () => [...document.querySelectorAll<HTMLElement>('[cmdk-item]')];
const texts = () => rows().map((row) => row.textContent);
const headings = () =>
  [...document.querySelectorAll('[cmdk-group-heading]')].map((each) => each.textContent);
const WITHOUT_LISTS = {
  'agents models': () => envelope({ claude: { models: [] }, codex: { models: [] } }),
};

test("with a setting to follow, the agent's setting is a choice to go back to", async () => {
  const picked = await show({ agent: 'claude', model: 'haiku' }, { follow: true });
  await pick(trigger(), "The agent's setting");
  expect(picked).toEqual([{ agent: 'claude', model: '' }]);
  expect(trigger()?.textContent).toBe('Claude CodeOpus 9.1default');
  await click(trigger());
  // Following is no model picked: no other picker offers it as recent.
  expect(headings()).not.toContain('Recent');
  await click(trigger());
  await pick(trigger(), 'Opus 9.1');
  expect(trigger()?.textContent).toBe('Claude CodeOpus 9.1');
});

test('a session starts on the default by its real name and tag, over every agent', async () => {
  const picked = await show({ agent: '', model: '' }, { agents: 'session', defaultAgent: 'codex' });
  expect(trigger()?.querySelector('[data-logo="codex"]')).not.toBeNull();
  expect(trigger()?.textContent).toBe('CodexGPT-9-Terndefault');
  await click(trigger());
  expect(headings()).toEqual(['Claude Code', 'Codex', 'Antigravity CLI']);
  expect(texts()).toEqual([
    'Opus 9.1Hard work, 1M',
    'Sonnet 9.1Simpler tasks, 1M',
    'Haiku 9.1Quick answers, 200K',
    'GPT-9-GullMost capable, 272K',
    'GPT-9-TernFast and cheap, 272Kdefault',
    'Gemini Neon',
    'Gemini Argon',
  ]);
  await click(trigger());
  await pick(trigger(), 'Sonnet 9.1');
  await pick(trigger(), 'Opus 9.1');
  expect(picked).toEqual([
    { agent: 'claude', model: 'sonnet' },
    // By its own name, so nothing else set for it can run in its place.
    { agent: 'claude', model: 'opus' },
  ]);
  expect(trigger()?.textContent).toBe('Claude CodeOpus 9.1');
  await click(trigger());
  expect(texts().slice(0, 2)).toEqual(['Opus 9.1Claude Code', 'Sonnet 9.1Claude Code']);
  expect(headings()[0]).toBe('Recent');
  await fill(document.querySelector<HTMLInputElement>('[cmdk-input]'), 'codex gpt-9-g');
  expect(texts()).toEqual(['GPT-9-GullMost capable, 272K']);
});

test('a bot gets no Antigravity, and a session gets it only where it is installed', async () => {
  await show({ agent: '', model: '' }, { agents: 'bot', defaultAgent: 'claude' });
  await click(trigger());
  expect(headings()).toEqual(['Claude Code', 'Codex']);
  await click(trigger());
  document.body.replaceChildren();
  await show(
    { agent: '', model: '' },
    { agents: 'session', defaultAgent: 'claude' },
    WITHOUT_LISTS,
  );
  await click(trigger());
  expect(headings()).toEqual(['Claude Code', 'Codex']);
});

test('where Mesa picks the agent, that is a choice of its own', async () => {
  const picked = await show({ agent: '', model: '' }, { agents: 'bot', unset: 'Mesa picks' });
  expect(trigger()?.textContent).toBe('DefaultMesa picks');
  await pick(trigger(), 'GPT-9-Gull');
  await pick(trigger(), 'Default');
  expect(picked.at(-1)).toEqual({ agent: '', model: '' });
});

test('a model the agent no longer lists stays in the list, checked', async () => {
  await show({ agent: 'claude', model: 'claude-opus-5-5' });
  expect(trigger()?.textContent).toBe('Claude CodeOpus 5.5');
  await click(trigger());
  expect(texts().at(-1)).toBe('Opus 5.5Picked before');
  expect(rows().at(-1)?.getAttribute('aria-checked')).toBe('true');
});

test('an agent with no list to read says so and keeps its default', async () => {
  await show({ agent: 'codex', model: '' }, {}, WITHOUT_LISTS);
  expect(trigger()?.textContent).toBe('CodexDefault model');
  await click(trigger());
  expect(texts()).toEqual(['Default modelIt did not list its models']);
});

test('a default whose name comes in while the list is open is found by that name', async () => {
  const read = deferred();
  await show({ agent: 'claude', model: '' }, {}, { 'agents models': () => read.promise });
  await click(trigger());
  expect(texts()).toEqual(['Default modelReading its models...']);
  await act(async () => {
    const models = [{ id: 'opus', name: 'Opus 9.1' }];
    read.resolve(envelope({ claude: { default: 'opus', models }, codex: { models: [] } }));
  });
  await fill(document.querySelector<HTMLInputElement>('[cmdk-input]'), 'opus');
  expect(texts()).toEqual(['Opus 9.1default']);
});
