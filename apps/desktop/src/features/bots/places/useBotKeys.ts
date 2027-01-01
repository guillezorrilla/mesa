import { boundKeys, shortcutFromKeys } from '@mesa/core/browser';
import { useEffect, useEffectEvent } from 'react';
import { useHeld } from '@/lib/keyboard/useHeld';
import type { Bots } from '../useBots';

/** The keys that open a bot's chat: 1 to 9 by its place in the sidebar, and the next and previous. */
export function useBotKeys(bots: Bots, shown: string | undefined) {
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const key = event.repeat ? undefined : shortcutFromKeys(event);
    if (!key) return;
    const { rows, shortcuts } = bots.places;
    const place = boundKeys('goToBot', shortcuts.goToBot).indexOf(key);
    const by = key === shortcuts.nextBot ? 1 : key === shortcuts.previousBot ? -1 : 0;
    if (place < 0 && !by) return;
    event.preventDefault();
    const at = rows.findIndex((bot) => bot.id === bots.ofSession(shown)?.id);
    // From no bot, the next is the first and the previous the last.
    const from = at < 0 && by < 0 ? 0 : at;
    const bot = by ? rows.at((from + by) % rows.length) : rows[place];
    if (bot) void bots.openChat(bot.name);
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => onKey(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);
}

/** The number of each bot by its id, while the modifiers of its key are held. */
export function useBotNumbers(bots: Bots | undefined): ReadonlyMap<string, number> {
  const held = useHeld(bots?.places.shortcuts.goToBot ?? '');
  const rows = held ? (bots?.places.rows ?? []) : [];
  return new Map(rows.slice(0, 9).map((bot, at) => [bot.id, at + 1]));
}
