import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';

/** The small choice in a wake's row, such as how often it comes. */
export function WakeSelect<T extends string>(props: {
  label: string;
  options: readonly (readonly [T, string])[];
  value: T;
  disabled: boolean;
  onChange: (value: T) => void;
}) {
  return (
    <NativeSelect
      size="sm"
      aria-label={props.label}
      className="h-7 py-0 text-xs"
      value={props.value}
      disabled={props.disabled}
      onChange={({ target }) => props.onChange(target.value as T)}
    >
      {props.options.map(([value, name]) => (
        <NativeSelectOption key={value} value={value}>
          {name}
        </NativeSelectOption>
      ))}
    </NativeSelect>
  );
}
