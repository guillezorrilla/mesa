// @vitest-environment happy-dom

import { useState } from 'react';
import { expect, test } from 'vitest';
import { click, fakeBridge, press, renderWithMesa } from '@/lib/testing';
import { AvatarPicker } from './AvatarPicker';
import { ANIMALS, animalBack, animalHead, animalPalette, animalSide } from './animalArt';
import { avatarParts, TILES } from './avatarId';
import { BotAvatar } from './BotAvatar';

test('every animal is a whole 16 by 16 head from each side, in colours it has', () => {
  expect(ANIMALS).toHaveLength(12);
  expect(Object.keys(TILES)).toHaveLength(8);
  for (const animal of ANIMALS)
    for (const map of [animalHead(animal), animalBack(animal), animalSide(animal)]) {
      expect(map.map((line) => line.length)).toEqual(Array(16).fill(16));
      for (const letter of map.join('').replaceAll('.', ''))
        expect(animalPalette(animal)).toHaveProperty(letter);
    }
});

test('an avatar this app does not draw shows as an animal all the same', () => {
  expect(avatarParts('fox-teal')).toEqual({ animal: 'fox', tile: 'teal' });
  const unknown = avatarParts('dragon-gold');
  expect(ANIMALS).toContain(unknown.animal);
  expect(avatarParts('dragon-gold')).toEqual(unknown);
});

test.each([
  ['needs-you', 'Needs you'],
  ['working', 'Working'],
  ['failed', 'Failed'],
  ['paused', 'Paused'],
  ['idle', undefined],
] as const)(
  'a bot that is %s has its own badge, named for a screen reader',
  async (state, label) => {
    const byTestId = await renderWithMesa(
      <BotAvatar avatar="fox-blue" size={32} state={state} />,
      fakeBridge().bridge,
    );
    const [avatar] = byTestId('bot-avatar');
    expect(avatar?.style.width).toBe('32px');
    expect(avatar?.querySelector('[role="img"]')?.getAttribute('aria-label')).toBe(label);
  },
);

test('the picker changes the animal or the colour, by click and by arrow', async () => {
  const picked: string[] = [];
  function Picker() {
    const [avatar, setAvatar] = useState('cat-blue');
    return (
      <AvatarPicker
        avatar={avatar}
        onPick={(next) => {
          picked.push(next);
          setAvatar(next);
        }}
      />
    );
  }
  await renderWithMesa(<Picker />, fakeBridge().bridge);
  const choice = (name: string) =>
    document.querySelector<HTMLElement>(`[role="radio"][aria-label="${name}"]`) ?? undefined;
  expect(document.querySelectorAll('[role="radio"]')).toHaveLength(20);
  expect(choice('cat')?.getAttribute('aria-checked')).toBe('true');
  await click(choice('owl'));
  await click(choice('pink'));
  choice('owl')?.focus();
  await press(choice('owl'), 'ArrowRight');
  expect(document.activeElement).toBe(choice('fox'));
  expect(picked.slice(0, 2)).toEqual(['owl-blue', 'owl-pink']);
});
