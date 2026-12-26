import type { ComponentProps, ReactNode } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { Wrong } from './useCompanyGuide';

/** One text to type, with what is wrong with it under it. */
export function GuideField({
  field,
  label,
  hint,
  wrong,
  onValue,
  ...input
}: {
  /** The managed key it fills in, which also names it to a refusal. */
  field: string;
  label: string;
  hint?: ReactNode;
  wrong: Wrong | undefined;
  onValue: (value: string) => void;
} & Omit<ComponentProps<typeof Input>, 'id' | 'onChange'>) {
  const id = `company-${field}`;
  const mine = wrong?.field === field ? wrong.message : undefined;
  return (
    <div className="grid content-start gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        autoComplete="off"
        spellCheck={false}
        aria-invalid={mine !== undefined}
        aria-describedby={mine || hint ? `${id}-said` : undefined}
        onChange={(event) => onValue(event.target.value)}
        {...input}
      />
      {(mine || hint) && (
        <div id={`${id}-said`}>
          {mine ? (
            <ErrorLine className="text-xs">{mine}</ErrorLine>
          ) : (
            <Muted size="xs">{hint}</Muted>
          )}
        </div>
      )}
    </div>
  );
}
