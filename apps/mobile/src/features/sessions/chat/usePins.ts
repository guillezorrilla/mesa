import { useSyncExternalStore } from 'react';
import { fileStore } from '@/lib/fileStore';
import { parseStringMap } from '@/lib/stringMap';
import { useMac } from '../../mac/useMac';

// Only message identifiers, never the contents of a conversation.
const pins = fileStore('chat-pins.json', parseStringMap, {});
export function usePins(id: string) {
  const { pairingId } = useMac();
  const saved = useSyncExternalStore(pins.subscribe, pins.get);
  const keyOf = (key: string) => JSON.stringify([pairingId, id, key]);
  return {
    pinned: (key: string) => Boolean(saved[keyOf(key)]),
    toggle(key: string) {
      const field = keyOf(key);
      const { [field]: was, ...other } = pins.get();
      pins.set(was ? other : { ...other, [field]: '1' });
    },
  };
}
