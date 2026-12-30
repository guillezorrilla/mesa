import { Input } from '@/components/ui/input';

/** The hidden text gives the input its natural width even on WebKit without field-sizing. */
export function BreadcrumbField({
  label,
  value,
  placeholder,
  onChange,
}: {
  label: string;
  value: string;
  placeholder: string;
  onChange: (value: string) => void;
}) {
  return (
    <span className="relative grid h-8 min-w-0 text-sm">
      <span
        aria-hidden
        className="invisible truncate whitespace-pre border border-transparent px-1"
      >
        {value || placeholder}
      </span>
      <Input
        aria-label={label}
        placeholder={placeholder}
        title={value || placeholder}
        className="absolute inset-0 h-8 self-center truncate border-transparent px-1 text-sm shadow-none focus:text-clip dark:bg-transparent"
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    </span>
  );
}
