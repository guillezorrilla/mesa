import { Check, ChevronDown } from 'lucide-react';
import { useState } from 'react';
import { MenuRow } from '@/components/controls/MenuRow';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { cn } from '@/lib/utils';
import { methodColor, methods } from './methodColor';

// Mirror the HTTP sender's token rules before accepting a custom method.
function problem(method: string) {
  if (method.length > 128) return 'Use at most 128 characters.';
  if (method.toUpperCase() === 'CONNECT') return 'CONNECT is unsupported.';
  if (/[^a-zA-Z0-9!#$%&'*+.^_`|~-]/.test(method))
    return 'Enter a valid HTTP method without spaces.';
  return '';
}

export function MethodMenu({
  value,
  onChange,
}: {
  value: string;
  onChange: (value: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState('');
  const error = problem(typed);
  function pick(method: string) {
    onChange(method);
    setOpen(false);
  }

  return (
    <Popover
      open={open}
      onOpenChange={(next) => {
        if (next) setTyped('');
        setOpen(next);
      }}
    >
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          aria-label="HTTP method"
          title={value}
          className="h-10 w-28 justify-between transition-none focus-visible:ring-2 focus-visible:ring-inset active:bg-accent data-[state=open]:bg-accent"
        >
          <span className={cn('truncate font-semibold', methodColor(value))}>{value}</span>
          <ChevronDown aria-hidden className="text-muted-foreground" />
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="start"
        aria-label="Choose HTTP method"
        className="w-48 max-h-(--radix-popover-content-available-height) overflow-auto rounded-lg p-1.5"
        onKeyDown={(e) => {
          if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
          e.preventDefault();
          const items = Array.from(e.currentTarget.querySelectorAll<HTMLElement>('button,input'));
          const pos = items.indexOf(e.target as HTMLElement);
          items[(pos + items.length + (e.key === 'ArrowUp' ? -1 : 1)) % items.length]?.focus();
        }}
      >
        {methods.map((method) => (
          <MenuRow
            key={method}
            aria-current={value === method}
            className="h-9 aria-[current=true]:bg-accent focus-visible:bg-accent"
            onClick={() => pick(method)}
          >
            <span className={cn('font-semibold', methodColor(method))}>{method}</span>
            {value === method && <Check aria-hidden className="ml-auto size-3.5" />}
          </MenuRow>
        ))}
        <div className="mt-1 border-t pt-1">
          <Input
            aria-label="New HTTP method"
            value={typed}
            placeholder="Type a new method"
            autoComplete="off"
            spellCheck={false}
            aria-invalid={!!error}
            onChange={(e) => setTyped(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                e.preventDefault();
                e.stopPropagation();
                if (typed && !error) pick(typed);
              }
            }}
          />
          <ErrorLine className="text-xs">{error}</ErrorLine>
        </div>
      </PopoverContent>
    </Popover>
  );
}
