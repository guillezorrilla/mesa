import { type FocusEvent, type KeyboardEvent, useState } from 'react';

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
  const { value } = props;
  const [draft, setDraft] = useState(value);
  const [error, setError] = useState('');
  const [shown, setShown] = useState(value);
  const [sent, setSent] = useState<string>();
  if (shown !== value) {
    setShown(value);
    // What was typed since it was sent is not saved yet, so it stays.
    if (draft === shown || draft === sent) {
      setDraft(value);
      setError('');
    }
  }
  const changed = draft !== value;
  const commit = () => {
    if (!changed) return;
    const parsed = props.parse ? props.parse(draft) : { value: draft };
    if ('error' in parsed) return setError(parsed.error);
    setSent(draft);
    props.onSave(parsed.value);
  };
  return {
    error,
    field: {
      value: draft,
      'aria-invalid': Boolean(error),
      onBlur: (_event: FocusEvent) => commit(),
      // The dialog around it stays on this Escape, which puts the text back (ActionDialog).
      'data-changed': changed || undefined,
      onChange: (event: { currentTarget: { value: string } }) => {
        setDraft(event.currentTarget.value);
        setError('');
      },
      onKeyDown: (event: KeyboardEvent) => {
        if (event.key === 'Escape') {
          // The pane around it stays too (paneEscape).
          if (changed) event.preventDefault();
          setDraft(value);
          setError('');
          props.onRevert?.();
        } else if (event.key === 'Enter' && !props.multiline) commit();
      },
    },
  };
}
