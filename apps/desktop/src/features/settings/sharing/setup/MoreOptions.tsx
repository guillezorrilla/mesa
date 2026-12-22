import { ChevronRight } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { cn } from '@/lib/utils';
import type { BucketSetupState } from './useBucketSetup';

const ROWS = {
  days: ['Delete old files after', 'Links last up to 7 days, so 8 is enough.'],
  folder: ['Folder', 'Mesa uses nothing outside it.'],
  key: ['Name of the key', 'So you know it when you see it at the provider.'],
} as const;
type Name = keyof typeof ROWS;

/** One option with what it does, and why it was refused. */
export function OptionRow({ setup, name }: { setup: BucketSetupState; name: Name }) {
  const [label, line] = ROWS[name];
  const id = `bucket-${name}`;
  const refused = setup.refusal?.field === name ? setup.refusal.message : undefined;
  return (
    <div className="grid grid-cols-[1fr_12rem] items-center gap-4 px-4 py-2.5">
      <div>
        <Label htmlFor={id} className="font-normal">
          {label}
        </Label>
        <Muted size="xs">{line}</Muted>
        {refused && (
          <p role="alert" className="text-xs text-destructive">
            {refused}
          </p>
        )}
      </div>
      <div className="flex items-center gap-2">
        <Input
          id={id}
          className="h-8"
          value={setup.options[name]}
          inputMode={name === 'days' ? 'numeric' : undefined}
          autoComplete="off"
          spellCheck={false}
          aria-invalid={Boolean(refused)}
          onChange={(event) => setup.change({ [name]: event.target.value.trim() })}
        />
        {name === 'days' && <Muted size="xs">days</Muted>}
      </div>
    </div>
  );
}

/** The rest, closed at first; it opens by itself when one of its values is refused. */
export function MoreOptions({ setup }: { setup: BucketSetupState }) {
  const [opened, setOpened] = useState(false);
  const field = setup.refusal?.field;
  const open = opened || (field !== undefined && field in ROWS);
  const names = (['days', 'folder', 'key'] as const).filter(
    (name) => name !== 'days' || !setup.keepOld,
  );
  return (
    <div className="grid gap-2">
      <button
        type="button"
        aria-expanded={open}
        className="flex w-fit items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
        onClick={() => setOpened(!open)}
      >
        <ChevronRight aria-hidden className={cn('size-4', open && 'rotate-90')} /> More options
      </button>
      {open && (
        <div className="divide-y rounded-lg border">
          {names.map((name) => (
            <OptionRow key={name} setup={setup} name={name} />
          ))}
        </div>
      )}
    </div>
  );
}
