// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test } from 'vitest';
import { fakeBridge, renderWithMesa } from '@/lib/testing';
import { rememberPick, useRecentPicks } from './recentPicks';

const Recent = () => <p>{useRecentPicks('model').join(', ')}</p>;

test('a pick in one field shows in the others already on screen', async () => {
  localStorage.clear();
  await renderWithMesa(<Recent />, fakeBridge({}).bridge);
  const said = () => document.querySelector('p')?.textContent;
  await act(async () => rememberPick('model', 'opus'));
  await act(async () => rememberPick('model', 'haiku'));
  expect(said()).toBe('haiku, opus');
});
