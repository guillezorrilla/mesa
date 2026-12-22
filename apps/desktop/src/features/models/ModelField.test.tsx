// @vitest-environment happy-dom
import { useState } from 'react';
import { expect, test } from 'vitest';
import { click, envelope, fakeBridge, press, renderWithMesa } from '@/lib/testing';
import { ModelField, type RunsWith } from './ModelField';

async function show(
  value: RunsWith,
  agents = false,
  answers: Parameters<typeof fakeBridge>[0] = {},
) {
  const picked: RunsWith[] = [];
  function Field() {
    const [now, setNow] = useState(value);
    const change = (next: RunsWith) => {
      picked.push(next);
      setNow(next);
    };
    return (
      <ModelField
        label="Model"
        agents={agents}
        defaultAgent="codex"
        value={now}
        onChange={change}
      />
    );
  }
  await renderWithMesa(<Field />, fakeBridge(answers).bridge);
  return picked;
}
const trigger = () =>
  document.querySelector<HTMLElement>('button[aria-label^="Model: "]') ?? undefined;
const rows = () => [...document.querySelectorAll<HTMLElement>('[cmdk-item]')];
const texts = () => rows().map((row) => row.textContent);
const agent = (name: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="radio"]')].find(
    (each) => each.textContent === name,
  );

test('the agent is picked first, then one of its models; each agent reads the same way', async () => {
  const picked = await show({ agent: '', model: '' }, true);
  expect(trigger()?.textContent).toBe('Default (GPT-9-Tern)');
  await click(trigger());
  expect(rows()).toEqual([]);
  await click(agent('Codex'));
  expect(texts()).toEqual([
    'Default (GPT-9-Tern)The model Codex is set to',
    'GPT-9-GullMost capable272K',
    'GPT-9-TernFast and cheap272K',
  ]);
  await click(agent('Antigravity'));
  expect(texts()).toEqual([
    'Default (Gemini Neon)The model Antigravity CLI is set to',
    'Gemini Neon',
    'Gemini Argon',
  ]);
  await click(agent('Claude Code'));
  expect(texts()).toEqual([
    'Default (Opus 9.1)The model Claude Code is set to',
    'Opus 9.1Hard work1M',
    'Sonnet 9.1Simpler tasks1M',
    'Haiku 9.1Quick answers200K',
  ]);
  expect(trigger()?.textContent).toBe('Default (Opus 9.1)');
  await click(rows()[2]);
  expect(picked.at(-1)).toEqual({ agent: 'claude', model: 'sonnet' });
  expect(rows()).toEqual([]);
  expect(trigger()?.textContent).toBe('Sonnet 9.1');
});

test('Antigravity is offered where it is installed, or where it is picked already', async () => {
  const without = {
    'agents models': () => envelope({ claude: { models: [] }, codex: { models: [] } }),
  };
  await show({ agent: '', model: '' }, true, without);
  await click(trigger());
  expect(agent('Codex')).toBeDefined();
  expect(agent('Antigravity')).toBeUndefined();
  await show({ agent: 'antigravity', model: '' }, true, without);
  await click([...document.querySelectorAll<HTMLElement>('button[aria-label^="Model: "]')].at(-1));
  expect(agent('Antigravity')).toBeDefined();
});

test('the keys move from the picked model and Enter picks', async () => {
  const picked = await show({ agent: 'claude', model: 'claude-opus-9-1' });
  await click(trigger());
  expect(rows().map((row) => row.getAttribute('aria-checked'))).toEqual([
    'false',
    'true',
    'false',
    'false',
  ]);
  const list = document.querySelector<HTMLElement>('[cmdk-root]') ?? undefined;
  expect(document.activeElement).toBe(list);
  await press(list, 'ArrowDown');
  await press(list, 'Enter');
  expect(picked).toEqual([{ agent: 'claude', model: 'sonnet' }]);
});

test('a model the agent no longer lists stays in the list, picked', async () => {
  await show({ agent: 'claude', model: 'claude-opus-5-5' });
  expect(trigger()?.textContent).toBe('Opus 5.5');
  await click(trigger());
  expect(texts().at(-1)).toBe('Opus 5.5Picked before');
  expect(rows().at(-1)?.getAttribute('aria-checked')).toBe('true');
});

test('an agent with no list to read says so and keeps its default', async () => {
  await show({ agent: 'codex', model: '' }, false, {
    'agents models': () => envelope({ claude: { models: [] }, codex: { models: [] } }),
  });
  await click(trigger());
  expect(texts()).toEqual(['DefaultThe model Codex is set to']);
  expect(document.body.textContent).toContain('Codex did not list its models.');
});
