import { randomUUID } from 'expo-crypto';
import { fileStore } from '@/lib/fileStore';
import { parseStringMap } from '@/lib/stringMap';
import { keyOf, withKey, withoutKey } from './sendKeyMap';

// Kept in a file beside the drafts: a phone that was closed before its Mac answered still sends the
// same text with the same key, and the Mac does it once.
const keys = fileStore('send-keys.json', parseStringMap, {});

/** The key for sending `text` from `slot` now. */
export function sendKey(slot: string, text: string) {
  const key = keyOf(keys.get(), slot, text, randomUUID());
  keys.set(withKey(keys.get(), slot, key, text));
  return key;
}

/** The Mac answered the send `key` from `slot`: the next one is another. */
export const sendAnswered = (slot: string, key: string) =>
  keys.set(withoutKey(keys.get(), slot, key));
