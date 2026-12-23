import { useCallback, useEffect, useRef, useState } from 'react';

/**
 * Puts text at the cursor of the selected session's prompt field: a saved prompt picked beside it,
 * or one the app sends (`request`), inserted once when its session is the one selected. The field
 * sits in the message box, which stays mounted, so a text waits in it while it is closed.
 */
export function usePromptInsert(
  request: { session: string; text: string } | undefined,
  selectedId: string | undefined,
) {
  const promptField = useRef<HTMLTextAreaElement>(null);
  const [boxOpen, setBoxOpen] = useState(false);
  const handledPromptInsert = useRef<typeof request>(undefined);
  const insertPrompt = useCallback((text: string) => {
    const field = promptField.current;
    if (!field) return;
    field.setRangeText(text, field.selectionStart, field.selectionEnd, 'end');
    field.focus();
  }, []);
  /** Inserts text without opening the box; false when the session shows no prompt field. */
  const putPrompt = useCallback(
    (text: string) => {
      if (!promptField.current) return false;
      insertPrompt(text);
      return true;
    },
    [insertPrompt],
  );
  /** Opens the message box the field sits in. */
  const showPrompt = useCallback(() => setBoxOpen(true), []);
  // A closed box's field takes no focus: it gets it once the box shows.
  useEffect(() => {
    if (boxOpen) promptField.current?.focus();
  }, [boxOpen]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another session starts with it closed.
  useEffect(() => setBoxOpen(false), [selectedId]);
  useEffect(() => {
    if (!request || request === handledPromptInsert.current || request.session !== selectedId)
      return;
    // A request the app sends shows the field, so the inserted text shows.
    if (!putPrompt(request.text)) return;
    showPrompt();
    handledPromptInsert.current = request;
  }, [request, selectedId, putPrompt, showPrompt]);
  return { promptField, boxOpen, setBoxOpen, insertPrompt, putPrompt, showPrompt };
}

/** What `usePromptInsert` returns. */
export type PromptInsert = ReturnType<typeof usePromptInsert>;
