import { Plus } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { CallLine } from './CallLine';
import { type ExampleDraft, MAX_ROWS } from './draft';

/** The answers a flow's calls can get, one for each method and path. */
export function ExampleRows({
  examples,
  edit,
  disabled,
}: {
  examples: ExampleDraft[];
  edit: (examples: ExampleDraft[]) => void;
  disabled: boolean;
}) {
  const change = (id: string, next: Partial<ExampleDraft>) =>
    edit(examples.map((row) => (row.id === id ? { ...row, ...next } : row)));
  return (
    <section aria-label="Flow call examples" className="grid gap-3 border-t pt-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <strong className="font-medium">Flow call examples</strong>
        <Button
          size="sm"
          variant="outline"
          disabled={disabled || examples.length >= MAX_ROWS}
          onClick={() =>
            edit([
              ...examples,
              { id: crypto.randomUUID(), method: 'GET', path: '/', status: '200', body: '{}' },
            ])
          }
        >
          <Plus />
          Add example
        </Button>
      </div>
      <p className="text-muted-foreground text-xs">
        A call must match the method and path exactly, or it gets HTTP 404 and fails. Saving keeps
        booleans, numbers up to six digits and one-word status, state, type, kind, result or phase
        values. All other text is masked.
      </p>
      {examples.length > 0 && (
        <ul className="grid divide-y rounded-md border">
          {examples.map((row, i) => (
            <li key={row.id} className="grid gap-2 p-3">
              <CallLine
                name={`Example ${i + 1}`}
                placeholder="/orders/42"
                value={row}
                change={(next) => change(row.id, next)}
                remove={() => edit(examples.filter((each) => each.id !== row.id))}
                disabled={disabled}
              >
                <Input
                  size="sm"
                  className="w-20 shrink-0"
                  type="number"
                  min={200}
                  max={599}
                  aria-label={`Example ${i + 1} status`}
                  disabled={disabled}
                  value={row.status}
                  onChange={(e) => change(row.id, { status: e.target.value })}
                />
              </CallLine>
              <Textarea
                className="max-h-48 font-mono"
                spellCheck={false}
                aria-label={`Example ${i + 1} body`}
                disabled={disabled}
                value={row.body}
                onChange={(e) => change(row.id, { body: e.target.value })}
              />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
