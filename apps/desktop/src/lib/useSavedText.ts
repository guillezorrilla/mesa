import type { FocusEvent, KeyboardEvent } from 'react';
import { useResetState } from './useResetState';

/**
 * Text that is saved when it changed and its field is left or Enter is pressed, and put back by
 * Escape. `parse` turns it into the stored value, or says why it cannot be one. `field` goes on
 * the input.
 */
export function useSavedText(props: {
  value: string;
  /** Enter adds a line instead of saving. */
  multiline?: boolean;
  parse?: (text: string) => { value: unknown } | { error: string };
  onSave: (value: unknown) => void;
  /** Escape put the text back. */
  onRevert?: () => void;
}) {
  const [draft, setDraft] = useResetState(props.value, props.value);
  const [error, setError] = useResetState('', props.value);
  const commit = () => {
    if (draft === props.value) return;
    const parsed = props.parse ? props.parse(draft) : { value: draft };
    if ('error' in parsed) setError(parsed.error);
    else props.onSave(parsed.value);
  };
  return {
    error,
    field: {
      value: draft,
      'aria-invalid': Boolean(error),
      onBlur: (_event: FocusEvent) => commit(),
      // The window around it stays on this Escape, which puts the text back.
      'data-changed': draft !== props.value || undefined,
      onChange: (event: { currentTarget: { value: string } }) => {
        setDraft(event.currentTarget.value);
        setError('');
      },
      onKeyDown: (event: KeyboardEvent) => {
        if (event.key === 'Escape') {
          setDraft(props.value);
          setError('');
          props.onRevert?.();
        } else if (event.key === 'Enter' && !props.multiline) commit();
      },
    },
  };
}
