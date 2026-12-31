import { Plus } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { CallLine } from './CallLine';
import { MAX_ROWS, type StepDraft } from './draft';

/** The calls after the first check, in order, each with the value it maps and its two ways on. */
export function StepRows({
  steps,
  edit,
  disabled,
}: {
  steps: StepDraft[];
  edit: (steps: StepDraft[]) => void;
  disabled: boolean;
}) {
  const change = (id: string, next: Partial<StepDraft>) =>
    edit(steps.map((row) => (row.id === id ? { ...row, ...next } : row)));
  const add = () =>
    edit([
      ...steps.map(
        (row, i): StepDraft =>
          i === steps.length - 1 && row.onTrue === 'pass' ? { ...row, onTrue: 'next' } : row,
      ),
      {
        id: crypto.randomUUID(),
        method: 'GET',
        path: '/',
        map: '/status',
        equals: '',
        onTrue: 'pass',
        onFalse: 'fail',
      },
    ]);
  const remove = (id: string) => {
    const left = steps.filter((row) => row.id !== id);
    // The last call has nothing after it to go on to.
    edit(
      left.map(
        (row, i): StepDraft =>
          i < left.length - 1
            ? row
            : {
                ...row,
                onTrue: row.onTrue === 'next' ? 'pass' : row.onTrue,
                onFalse: row.onFalse === 'next' ? 'fail' : row.onFalse,
              },
      ),
    );
  };
  return (
    <section aria-label="Flow calls" className="grid gap-3 border-t pt-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <strong className="font-medium">Calls</strong>
        <Button
          size="sm"
          variant="outline"
          disabled={disabled || steps.length >= MAX_ROWS}
          onClick={add}
        >
          <Plus />
          Add call
        </Button>
      </div>
      <p className="text-muted-foreground text-xs">
        Each call gets an answer from the Mock tab's examples. Use {'{value}'} as a path segment for
        what the step before it mapped. A POST also sends it as value.
      </p>
      {steps.length > 0 && (
        <ol className="grid">
          {steps.map((row, i) => (
            <li key={row.id} className="grid grid-cols-[1.5rem_minmax(0,1fr)] gap-3">
              <span aria-hidden className="flex flex-col items-center">
                <span className="grid size-6 shrink-0 place-items-center rounded-full border bg-panel text-xs tabular-nums">
                  {i + 1}
                </span>
                {i < steps.length - 1 && <span className="w-px flex-1 bg-border" />}
              </span>
              <div className="grid gap-2 pb-5">
                <CallLine
                  name={`Call ${i + 1}`}
                  placeholder="/orders/{value}"
                  value={row}
                  change={(next) => change(row.id, next)}
                  remove={() => remove(row.id)}
                  disabled={disabled}
                />
                <div className="grid grid-cols-2 gap-2">
                  <Label className="grid gap-1 text-xs">
                    Map JSON path
                    <Input
                      size="sm"
                      className="font-mono"
                      aria-label={`Call ${i + 1} JSON path`}
                      placeholder="/status"
                      disabled={disabled}
                      value={row.map}
                      onChange={(e) => change(row.id, { map: e.target.value })}
                    />
                  </Label>
                  <Label className="grid gap-1 text-xs">
                    Equals
                    <Input
                      size="sm"
                      className="font-mono"
                      aria-label={`Call ${i + 1} expected value`}
                      placeholder="Any value"
                      disabled={disabled}
                      value={row.equals}
                      onChange={(e) => change(row.id, { equals: e.target.value })}
                    />
                  </Label>
                  {(['onTrue', 'onFalse'] as const).map((way) => (
                    <Label key={way} className="grid gap-1 text-xs">
                      {way === 'onTrue' ? 'If it matches' : 'If it does not'}
                      <NativeSelect
                        size="sm"
                        aria-label={`Call ${i + 1} ${way === 'onTrue' ? 'match' : 'mismatch'}`}
                        disabled={disabled}
                        value={row[way]}
                        onChange={(e) =>
                          change(row.id, { [way]: e.target.value as StepDraft['onTrue'] })
                        }
                      >
                        {i < steps.length - 1 && <option value="next">Call {i + 2}</option>}
                        <option value="again">Call {i + 1} again</option>
                        <option value="pass">Pass</option>
                        <option value="fail">Fail</option>
                      </NativeSelect>
                    </Label>
                  ))}
                  {[row.onTrue, row.onFalse].includes('again') && (
                    <Label className="grid gap-1 text-xs">
                      Repeats at most
                      <Input
                        size="sm"
                        type="number"
                        min={1}
                        max={20}
                        required
                        aria-label={`Call ${i + 1} repeats`}
                        disabled={disabled}
                        value={row.repeat ?? 10}
                        onChange={(e) => change(row.id, { repeat: Number(e.target.value) })}
                      />
                    </Label>
                  )}
                </div>
              </div>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
