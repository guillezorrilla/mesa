import { type ComponentProps, useId } from 'react';
import { Checkbox } from '@/components/ui/checkbox';

/** A choice of the start chooser: the whole row ticks its checkbox. */
export function CheckRow({
  label,
  description,
  checked,
  disabled,
  onChange,
  ...props
}: Omit<ComponentProps<'label'>, 'onChange'> & {
  label: string;
  /** What it does, for a screen reader; a tooltip around the row shows it. */
  description?: string;
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
}) {
  const id = useId();
  return (
    <label
      {...props}
      htmlFor={id}
      className="flex h-8.5 items-center gap-2.5 rounded-md px-2 text-[13px] hover:bg-accent/60"
    >
      <Checkbox
        id={id}
        aria-label={label}
        aria-description={description}
        checked={checked}
        disabled={disabled}
        onCheckedChange={(to) => onChange(to === true)}
      />
      {label}
    </label>
  );
}
