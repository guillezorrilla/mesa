import { MacCallError } from '@mesa/core/phone';
import { startTransition, useActionState, useRef, useState } from 'react';
import { haptic } from '@/lib/haptics';
import { outcomeFeel } from '@/lib/outcomeFeel';
import { useMac } from '../mac/useMac';
import { tabOf, withEndings, withKey } from './editText';

/** A text file as read or saved: its text, and the revision that names it. */
export type TextFile = { text: string; revision: string };

/** Why the last save did not land: the file changed on the Mac, or an error in words. */
type Failure = { stale: true } | { error: string };

/** Editing one text file: its text as typed, keys put in at the cursor, and its save. */
export function useFileEdit(
  { id, path, file }: { id: string; path: string; file: TextFile },
  onSaved: (file: TextFile) => void,
) {
  const link = useMac();
  const [text, setText] = useState(file.text);
  const [asked, setAsked] = useState(false);
  const cursor = useRef({ start: 0, end: 0 });
  const [failure, act, saving] = useActionState(async (): Promise<Failure | undefined> => {
    const saved = withEndings(file.text, text);
    try {
      const call = { method: 'write', id, path, text: saved, revision: file.revision } as const;
      const answer = await link.call(call);
      haptic(answer.status === 'stale' ? 'warning' : outcomeFeel(answer));
      if (answer.status === 'saved') {
        startTransition(() => onSaved({ text: saved, revision: answer.revision }));
        return undefined;
      }
      startTransition(() => setAsked(true));
      return { stale: true };
    } catch (error) {
      haptic('error');
      return { error: saveErrorText(error) };
    }
  }, undefined);
  return {
    text,
    setText,
    dirty: text !== file.text,
    saving,
    save: () => startTransition(act),
    error: failure && 'error' in failure ? failure.error : undefined,
    /** The file changed on the Mac: what to do is asked until `keepEditing`. */
    stale: asked,
    keepEditing: () => setAsked(false),
    onSelection: (selection: { start: number; end: number }) => {
      cursor.current = selection;
    },
    typeKey: (key: string) =>
      setText(withKey(text, cursor.current, key === 'Tab' ? tabOf(text) : key)),
  };
}

/** Why a save failed. One a sleeping Mac gets later still lands, unless the file changes first. */
function saveErrorText(error: unknown) {
  if (error instanceof MacCallError && error.reason === 'timeout')
    return 'Your Mac has not answered; it may be asleep. Your text is still here: save again when it is awake.';
  return error instanceof Error ? error.message : String(error);
}
