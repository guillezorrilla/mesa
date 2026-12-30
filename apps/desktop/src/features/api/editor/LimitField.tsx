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
  const [draft, edit] = useState<{ original: number; text: string }>();
  const valid = (text: string) => /^\d+$/.test(text) && +text >= min && +text <= max;
  const invalid = draft !== undefined && !valid(draft.text);
  return (
    <div className="text-right">
      <Input
        id={id}
        size="sm"
        inputMode="numeric"
        className="w-28 text-right tabular-nums"
        value={draft?.text ?? value}
        aria-invalid={invalid}
        disabled={disabled}
        onChange={(e) => {
          const text = e.target.value;
          const original = draft?.original ?? value;
          edit({ original, text });
          const next = valid(text) ? +text : original;
          if (next !== value) onChange(next);
        }}
        onBlur={() => edit(undefined)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') e.currentTarget.blur();
          if (e.key === 'Escape' && draft) {
            onChange(draft.original);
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
