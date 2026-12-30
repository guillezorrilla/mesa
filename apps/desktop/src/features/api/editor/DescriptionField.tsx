import { useId } from 'react';
import { Textarea } from '@/components/ui/textarea';

export function DescriptionField({
  value,
  onChange,
}: {
  value: string;
  onChange: (value: string) => void;
}) {
  const id = useId();
  return (
    <label htmlFor={id} className="flex flex-col gap-2">
      Request description
      <Textarea
        id={id}
        className="min-h-24 flex-1 resize-none"
        value={value}
        placeholder="Describe this request"
        onChange={(e) => onChange(e.target.value)}
      />
    </label>
  );
}
