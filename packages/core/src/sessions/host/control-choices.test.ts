import { expect, test } from 'vitest';
import { controlChoices } from './control-choices.js';

const codex = {
  agent: 'codex',
  model: 'gpt-tern',
  models: ['gpt-tern', 'gpt-gull'],
  efforts: ['low', 'high'],
  modes: ['read-only', 'plan'],
} as const;
const labels = (controls: object) =>
  controlChoices({ ...codex, models: [...codex.models], ...controls }).efforts.map((e) => e.label);

test('the efforts are those its model takes, or the session list where the agent names none', () => {
  const modelEfforts = { 'gpt-tern': ['low', 'max', 'ultra'], 'gpt-gull': ['xhigh'] };
  expect(labels({ modelEfforts })).toEqual(['Low', 'Max', 'Ultra']);
  expect(labels({ modelEfforts, model: 'gpt-gull' })).toEqual(['Extra']);
  expect(labels({ modelEfforts, model: 'gpt-heron' })).toEqual(['Low', 'High']);
  expect(labels({})).toEqual(['Low', 'High']);
});

test("Codex's plan mode is named beside its approval presets", () => {
  const { modes } = controlChoices({ ...codex, models: [...codex.models] });
  expect(modes.map((m) => m.label)).toEqual(['Read only', 'Plan']);
});
