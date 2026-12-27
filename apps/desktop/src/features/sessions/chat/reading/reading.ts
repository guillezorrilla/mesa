import { createContext, use, useState } from 'react';
import { useProfileKeptLive } from '@/lib/profileKept';

const defaults = {
  width: 'comfortable' as 'compact' | 'comfortable' | 'full',
  size: 15,
  timestamps: true,
  stats: true,
  steps: false,
  thinking: false,
  sticky: true,
  minimap: true,
  divider: true,
  shortcut: 'enter' as 'enter' | 'command',
  spellcheck: true,
  wrap: false,
  wideTables: false,
  smooth: true,
};
type Reading = typeof defaults;
export const ChatReading = createContext({
  settings: defaults,
  save: (_patch: Partial<Reading>) => {},
});
export function useChatReading() {
  const [saved, keep] = useProfileKeptLive<Partial<Reading>>('chat', 'reading', {});
  const settings = { ...defaults, ...saved };
  return { settings, save: (patch: Partial<Reading>) => keep((last) => ({ ...last, ...patch })) };
}

// The window recycles rows. Remember explicit choices for this visit only.
export const RowChoices = createContext<Map<string, unknown> | null>(null);
export function useRowChoice<T>(id: string, initial: T) {
  const choices = use(RowChoices);
  const [value, setValue] = useState(() => choices?.get(id) as T | undefined);
  return [
    value ?? initial,
    (next: T) => {
      choices?.set(id, next);
      setValue(next);
    },
  ] as const;
}
