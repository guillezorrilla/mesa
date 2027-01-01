import type { ComponentProps } from 'react';
import { Input } from '@/components/ui/input';
import { useSavedText } from '@/lib/useSavedText';

/** A text setting of a bot, saved when its field is left or Enter is pressed (useSavedText). */
export function SavedInput({
  saved,
  onSave,
  onRevert,
  ...input
}: {
  saved: string;
  onSave: (text: string) => void;
  onRevert: () => void;
} & Omit<ComponentProps<typeof Input>, 'value' | 'onChange' | 'onBlur' | 'onKeyDown'>) {
  const { field } = useSavedText({
    value: saved,
    onSave: (text) => onSave(String(text)),
    onRevert,
  });
  return <Input {...input} {...field} />;
}
