import { Check, ChevronDown } from 'lucide-react';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Command, CommandInput, CommandItem, CommandList } from '@/components/ui/command';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { substringFilter } from '@/lib/text/substringFilter';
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
  const choices = new Set(methods);
  if (value && !problem(value)) choices.add(value);
  const custom = typed && !error && !choices.has(typed.toUpperCase()) && !choices.has(typed);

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
      <PopoverContent align="start" aria-label="Choose HTTP method" className="w-52 p-0">
        <Command label="HTTP method" defaultValue={value} filter={substringFilter} loop>
          <CommandInput
            value={typed}
            onValueChange={setTyped}
            spellCheck={false}
            placeholder="Find or type a method"
            aria-invalid={!!error}
            className="text-[13px]"
          />
          <CommandList className="max-h-[min(18rem,calc(var(--radix-popover-content-available-height)-2.5rem))] p-1">
            {[...choices].map((method) => (
              <CommandItem
                key={method}
                value={method}
                aria-checked={value === method}
                title={method}
                onSelect={() => pick(method)}
              >
                <span className={cn('truncate font-semibold', methodColor(method))}>{method}</span>
                {value === method && <Check aria-hidden className="ml-auto size-3.5" />}
              </CommandItem>
            ))}
            {custom && (
              <CommandItem key={typed} value={typed} onSelect={() => pick(typed)}>
                Use{' '}
                <span className="truncate font-mono" title={typed}>
                  {typed}
                </span>
              </CommandItem>
            )}
          </CommandList>
          <ErrorLine className="px-3 pb-2 text-xs">{error}</ErrorLine>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
