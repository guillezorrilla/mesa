import type { ComponentProps } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import { useSavedText } from '@/lib/useSavedText';

/** A text setting of a bot, saved when its field is left or Enter is pressed (useSavedText). */
export function SavedInput({
  saved,
  needed,
  onSave,
  onRevert,
  ...input
}: {
  saved: string;
  /** Why it cannot be left empty. */
  needed?: string;
  onSave: (text: string) => void;
  onRevert?: () => void;
} & Omit<ComponentProps<typeof Input>, 'value' | 'onChange' | 'onBlur' | 'onKeyDown'>) {
  const { error, field } = useSavedText({
    value: saved,
    parse: (text) => (needed && !text.trim() ? { error: needed } : { value: text }),
    onSave: (text) => onSave(String(text)),
    onRevert,
  });
  return (
    <>
      <Input {...input} {...field} />
      {error && <ErrorLine className="basis-full">{error}</ErrorLine>}
    </>
  );
}
