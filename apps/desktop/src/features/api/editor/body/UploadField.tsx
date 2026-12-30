import { useRef } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

export function UploadField({
  label,
  name,
  file,
  choose,
  disabled,
}: {
  label: string;
  name?: string;
  file?: File;
  choose: (file: File) => void;
  disabled?: boolean;
}) {
  const input = useRef<HTMLInputElement>(null);
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Input
        type="file"
        ref={input}
        aria-label={label}
        className="hidden"
        disabled={disabled}
        onChange={(event) => {
          const selected = event.target.files?.[0];
          if (selected) choose(selected);
          event.target.value = '';
        }}
      />
      <Button
        type="button"
        size="sm"
        variant="outline"
        disabled={disabled}
        aria-label={`Choose file for ${label}`}
        onClick={() => input.current?.click()}
      >
        Choose file
      </Button>
      <span className="break-all text-xs text-muted-foreground" aria-live="polite">
        {file ? `${file.name} (${file.size} bytes)` : name && `${name} (not selected)`}
      </span>
    </div>
  );
}
