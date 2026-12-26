import type { KeyboardEvent } from 'react';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { useResetState } from '@/lib/useResetState';
import { Held } from '../Held';
import { useSettings } from '../useSettings';

/**
 * Text saved when it changes and the field is left or Enter is pressed; `parse` turns it into the
 * stored value and says why it cannot be one.
 */
export function TextField(props: {
  id: string;
  /** Its key in the config, when a company may set it. */
  path?: string;
  value: string;
  placeholder?: string;
  className?: string;
  /** One entry per line; Enter adds a line instead of saving. */
  multiline?: boolean;
  parse?: (text: string) => { value: unknown } | { error: string };
  onSave: (value: unknown) => void;
}) {
  const { acting } = useSettings();
  const [draft, setDraft] = useResetState(props.value, props.value);
  const [error, setError] = useResetState('', props.value);
  const commit = () => {
    if (draft === props.value) return;
    const parsed = props.parse ? props.parse(draft) : { value: draft };
    if ('error' in parsed) setError(parsed.error);
    else props.onSave(parsed.value);
  };
  const field = {
    id: props.id,
    value: draft,
    placeholder: props.placeholder,
    disabled: acting,
    'aria-invalid': Boolean(error),
    onBlur: commit,
    // The window around it stays on this Escape, which puts the text back.
    'data-changed': draft !== props.value || undefined,
    onKeyDown: (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setDraft(props.value);
        setError('');
      } else if (event.key === 'Enter' && !props.multiline) commit();
    },
  };
  return (
    <Held id={props.id} path={props.path} value={props.value || 'Empty'}>
      <span className="block">
        {props.multiline ? (
          <Textarea
            {...field}
            rows={3}
            className={props.className ?? 'w-full font-mono text-xs'}
            onChange={(event) => {
              setDraft(event.currentTarget.value);
              setError('');
            }}
          />
        ) : (
          <Input
            {...field}
            className={props.className ?? 'w-64 font-mono text-xs'}
            onChange={(event) => {
              setDraft(event.currentTarget.value);
              setError('');
            }}
          />
        )}
        {error && (
          <span role="alert" className="mt-1 block text-xs text-destructive">
            {error}
          </span>
        )}
      </span>
    </Held>
  );
}
