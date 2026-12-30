import type { ApiCheck } from '@mesa/core/browser';
import { NativeSelect } from '@/components/ui/native-select';
import { CheckFields } from './CheckFields';
import { checkOf, kinds } from './check';

/** Edits one check in its row. Each change is kept as it is made, and Enter in a field closes it. */
export function CheckEditor({
  check,
  n,
  invalid,
  note,
  change,
  done,
}: {
  check: ApiCheck;
  n: number;
  invalid: boolean;
  note: string;
  change: (check: ApiCheck) => void;
  done: () => void;
}) {
  return (
    <fieldset
      aria-label={`Check ${n}`}
      className="flex flex-wrap gap-2 pt-1 pb-2 pl-7"
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing) return;
        if (event.key === 'Enter' && event.target instanceof HTMLInputElement) done();
      }}
    >
      <div className="w-48">
        <NativeSelect
          autoFocus
          size="sm"
          aria-label={`Check type ${n}`}
          value={check.kind}
          onChange={(e) => change(checkOf(e.target.value as ApiCheck['kind'], check))}
        >
          {Object.entries(kinds).map(([kind, label]) => (
            <option key={kind} value={kind}>
              {label}
            </option>
          ))}
        </NativeSelect>
      </div>
      <div className="flex min-w-48 flex-1 gap-2">
        <CheckFields check={check} n={n} invalid={invalid} note={note} change={change} />
      </div>
    </fieldset>
  );
}
