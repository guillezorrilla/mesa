import { useState } from 'react';
import { Input } from '@/components/ui/input';
export function LimitField({
  id,
  value,
  min,
  max,
  onChange,
  disabled,
}: {
  id: string;
  value: number;
  min: number;
  max: number;
  disabled?: boolean;
  onChange: (value: number) => void;
}) {
  const [draft, edit] = useState<string>();
  const valid = (text: string) => /^\d+$/.test(text) && +text >= min && +text <= max;
  const invalid = draft !== undefined && !valid(draft);
  return (
    <div className="text-right">
      <Input
        id={id}
        size="sm"
        inputMode="numeric"
        className="w-28 text-right tabular-nums"
        value={draft ?? value}
        aria-invalid={invalid}
        disabled={disabled}
        onChange={(e) => edit(e.target.value)}
        onBlur={() => {
          if (draft !== undefined && valid(draft) && +draft !== value) onChange(+draft);
          edit(undefined);
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter') e.currentTarget.blur();
          if (e.key === 'Escape' && draft !== undefined) {
            e.stopPropagation();
            edit(undefined);
          }
        }}
      />
      {invalid && (
        <div role="alert" className="text-xs text-state-failed">
          Use {min} to {max}
        </div>
      )}
    </div>
  );
}
