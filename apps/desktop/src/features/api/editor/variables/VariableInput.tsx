import { Eye, EyeOff } from 'lucide-react';
import { type ComponentProps, useLayoutEffect, useRef, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Input } from '@/components/ui/input';
import { cn } from '@/lib/utils';
import { needsValue } from './scope';
import { useVariables } from './VariableFields';

export const tokenLook = (known: boolean) =>
  known
    ? 'rounded-sm bg-state-working/10 text-state-working ring-1 ring-state-working/30 ring-inset'
    : 'rounded-sm bg-state-failed/10 text-state-failed underline decoration-dotted';

/** A name being typed is no secret, so it shows while the rest of a masked field does not. */
const isName = (text: string) => /^\s*\{\{[^{}]*\}{0,2}\s*$/.test(text);

/** A text field that marks its variables. A secret one is masked, except for a variable's name. */
export function VariableInput({
  value,
  secret = false,
  className,
  onChange,
  ...props
}: Omit<ComponentProps<typeof Input>, 'value' | 'type'> & { value: string; secret?: boolean }) {
  const known = useVariables();
  const [shown, show] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const caret = useRef<number>(null);
  const masked = secret && !shown && !isName(value);
  const parts = value.split(/(\{\{[^{}]+\}\})/);
  const marked = parts.length > 1;
  // A field that starts or stops being masked loses its caret in some engines.
  // biome-ignore lint/correctness/useExhaustiveDependencies: It follows the type of the field.
  useLayoutEffect(() => {
    const field = input.current;
    if (field && caret.current !== null && field.ownerDocument.activeElement === field)
      field.setSelectionRange(caret.current, caret.current);
  }, [masked]);
  return (
    <div className="relative min-w-0">
      <Input
        ref={input}
        type={masked ? 'password' : 'text'}
        autoComplete={secret ? 'new-password' : 'off'}
        spellCheck={false}
        {...props}
        value={value}
        className={cn(
          'peer focus-visible:transition-none',
          secret && 'pr-9',
          className,
          marked && 'not-focus:text-transparent',
        )}
        onChange={(event) => {
          caret.current = event.target.selectionStart;
          onChange?.(event);
        }}
      />
      {marked && (
        <div
          aria-hidden
          className={cn(
            'pointer-events-none absolute inset-0 flex items-center px-3 text-xs peer-focus:hidden',
            className,
            secret && 'pr-9',
          )}
        >
          <span className="truncate whitespace-pre">
            {parts.map((part, i) => (
              <span
                // biome-ignore lint/suspicious/noArrayIndexKey: Equal parts are told apart by place.
                key={i}
                className={
                  i % 2
                    ? tokenLook(!needsValue(known.get(part.slice(2, -2).trim())?.row.value))
                    : undefined
                }
              >
                {i % 2 || !masked ? part : part && '••••'}
              </span>
            ))}
          </span>
        </div>
      )}
      {secret && (
        <IconButton
          icon={shown ? EyeOff : Eye}
          label={shown ? 'Hide value' : 'Show value'}
          size="icon-xs"
          className="absolute inset-y-0 right-1.5 my-auto"
          onClick={() => show(!shown)}
        />
      )}
    </div>
  );
}
