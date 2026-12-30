import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import type { StepDraft } from './draft';

type Target = Pick<StepDraft, 'method' | 'path'>;

/** The method and path of an example or a call, and the button that removes it. */
export function CallLine({
  name,
  placeholder,
  value,
  change,
  remove,
  disabled,
  children,
}: {
  /** Which one, for a screen reader, such as "Call 2". */
  name: string;
  placeholder: string;
  value: Target;
  change: (next: Partial<Target>) => void;
  remove: () => void;
  disabled: boolean;
  children?: ReactNode;
}) {
  return (
    <div className="flex items-center gap-2">
      <div className="w-24 shrink-0">
        <NativeSelect
          size="sm"
          aria-label={`${name} method`}
          disabled={disabled}
          value={value.method}
          onChange={(e) => change({ method: e.target.value === 'POST' ? 'POST' : 'GET' })}
        >
          <option>GET</option>
          <option>POST</option>
        </NativeSelect>
      </div>
      <Input
        size="sm"
        className="font-mono"
        aria-label={`${name} path`}
        placeholder={placeholder}
        disabled={disabled}
        value={value.path}
        onChange={(e) => change({ path: e.target.value })}
      />
      {children}
      <IconButton
        icon={X}
        label={`Remove ${name.toLowerCase()}`}
        disabled={disabled}
        onClick={remove}
      />
    </div>
  );
}
