import { ArrowUpRight, Braces, Eye, EyeOff } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { needsValue, resolveVariable, type VariableScope } from './scope';

export function VariableMenu({
  scope,
  names,
  token,
  className,
}: {
  scope: VariableScope;
  names: string[];
  token?: string;
  className?: string;
}) {
  const [open, setOpen] = useState(false);
  const [picked, pick] = useState('');
  const name = token ? token.slice(2, -2).trim() : names.includes(picked) ? picked : names[0];
  if (!name) return null;
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        {token ? (
          <Button
            type="button"
            variant="ghost"
            tabIndex={-1}
            aria-label={`Inspect ${name}`}
            className={`pointer-events-auto h-6 px-0 align-baseline font-normal transition-none hover:underline focus-visible:ring-inset active:bg-accent ${className}`}
          >
            {token}
          </Button>
        ) : (
          <IconButton
            icon={Braces}
            label="Inspect URL variables"
            className="absolute top-0.5 right-1"
          />
        )}
      </PopoverTrigger>
      <PopoverContent
        aria-label="URL variables"
        data-literal=""
        align={token ? 'start' : 'end'}
        className="w-80 space-y-2 p-3 text-sm"
      >
        {!token && names.length > 1 ? (
          <NativeSelect
            aria-label="Variable name"
            value={name}
            size="sm"
            onChange={(e) => pick(e.target.value)}
          >
            {names.map((key) => (
              <option key={key} value={key}>{`{{${key}}}`}</option>
            ))}
          </NativeSelect>
        ) : (
          <div className="truncate font-mono font-medium">{`{{${name}}}`}</div>
        )}
        {open && <ValueField key={name} name={name} scope={scope} close={() => setOpen(false)} />}
      </PopoverContent>
    </Popover>
  );
}

function ValueField({
  name,
  scope,
  close,
}: {
  name: string;
  scope: VariableScope;
  close: () => void;
}) {
  const [show, reveal] = useState(false);
  const [draft, edit] = useState<string>();
  const sources = resolveVariable(scope, name);
  const active = sources[0];
  const required = needsValue(active?.row.value);

  function apply() {
    if (!active || draft === undefined) return;
    const next = active.source.variables.map((row, i) =>
      i === active.index ? { ...row, value: draft } : row,
    );
    scope.change(active.kind, next);
    close();
  }
  return (
    <>
      {active ? (
        <div className="flex items-center gap-1">
          <Input
            aria-label={`Value for ${name}`}
            aria-description={required ? 'Required at send' : undefined}
            className="font-mono"
            type={show ? 'text' : 'password'}
            autoComplete="off"
            spellCheck={false}
            value={draft ?? (show ? active.row.value : '')}
            placeholder={!required && draft === undefined ? '••••••••' : 'Empty value'}
            onChange={(event) => edit(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
                event.preventDefault();
                apply();
              }
            }}
          />
          <IconButton
            icon={show ? EyeOff : Eye}
            label={show ? 'Hide value' : 'Reveal value'}
            onClick={() => reveal(!show)}
          />
          {draft !== undefined && (
            <Button type="button" size="sm" onClick={apply}>
              Apply
            </Button>
          )}
        </div>
      ) : (
        <p className="text-xs text-muted-foreground">
          No enabled value. Add one in the collection or supply it when sending.
        </p>
      )}
      {(active ? sources : [{ kind: 'collection' as const, source: scope.collection }]).map(
        ({ kind, source }, i) => (
          <Button
            key={kind}
            type="button"
            variant="ghost"
            size="sm"
            aria-label={`Open ${kind} variables`}
            className="w-full justify-start gap-2 px-1 disabled:opacity-50"
            disabled={draft !== undefined}
            onClick={() => {
              close();
              scope.jump(kind);
            }}
          >
            <span className="text-xs text-muted-foreground">
              {kind === 'environment' ? 'Environment' : 'Collection'}
            </span>
            <span className="min-w-0 truncate">{source.name}</span>
            {active && (required || sources.length > 1) && (
              <span className="ml-auto text-xs text-muted-foreground">
                {i > 0 ? 'Overridden' : required ? 'Required at send' : 'In use'}
              </span>
            )}
            <ArrowUpRight aria-hidden className="ml-auto text-muted-foreground" />
          </Button>
        ),
      )}
    </>
  );
}
