import type { ApiCheck, ApiResponse } from '@mesa/core/browser';
import { Plus, Sparkles, X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';

const defaults = { status: 200, withinMs: 500, jsonPointer: '/id' };
const labels = {
  status: 'Status equals',
  withinMs: 'Response within (ms)',
  jsonPointer: 'JSON contains path',
};
function check(kind: ApiCheck['kind'], value: string | number): ApiCheck {
  return kind === 'jsonPointer' ? { kind, value: String(value) } : { kind, value: Number(value) };
}
export function TestsPanel({
  checks,
  change,
  ask,
  response,
}: {
  checks: ApiCheck[];
  change: (checks: ApiCheck[]) => void;
  ask: () => void;
  response?: ApiResponse;
}) {
  const add = () => {
    const kind = checks.length === 0 ? 'status' : checks.length === 1 ? 'withinMs' : 'jsonPointer';
    change([...checks, check(kind, defaults[kind])]);
  };
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center gap-2">
        <h3 className="mr-auto font-medium">Run on send</h3>
        <Button size="sm" variant="ghost" onClick={ask}>
          <Sparkles />
          Find or suggest tests
        </Button>
        <Button size="sm" variant="outline" disabled={checks.length >= 32} onClick={add}>
          <Plus />
          Add test
        </Button>
      </div>
      {checks.length === 0 && (
        <p className="text-muted-foreground">
          Check the status, response time or a JSON field. Results appear with each response.
        </p>
      )}
      {checks.map(({ kind, value }, i) => {
        const update = (row: ApiCheck) => change(checks.map((c, j) => (i === j ? row : c)));
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: Editable conditions may be identical.
          <div key={i} className="grid grid-cols-[minmax(10rem,14rem)_1fr_auto] items-center gap-2">
            <NativeSelect
              aria-label={`Test ${i + 1}`}
              value={kind}
              onChange={(e) => {
                const k = e.target.value as ApiCheck['kind'];
                update(check(k, defaults[k]));
              }}
            >
              {Object.entries(labels).map(([k, v]) => (
                <option key={k} value={k}>
                  {v}
                </option>
              ))}
            </NativeSelect>
            <Input
              aria-label={`Expected value ${i + 1}`}
              type={kind === 'jsonPointer' ? 'text' : 'number'}
              value={value || ''}
              placeholder={String(defaults[kind])}
              onChange={(e) => update(check(kind, e.target.value))}
            />
            <IconButton
              icon={X}
              label={`Remove test ${i + 1}`}
              onClick={() => change(checks.filter((_, j) => i !== j))}
            />
          </div>
        );
      })}
      {checks.some((t) => t.kind === 'jsonPointer') && (
        <p className="text-xs text-muted-foreground">
          Use a JSON pointer like /items/0/id for the first item's ID.
        </p>
      )}
      {response?.outcomes?.length ? (
        <div className="space-y-1 border-t pt-3">
          <h4 className="font-medium">Last send</h4>
          {response.outcomes.map((out, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: Test results follow the order of the last send.
            <div key={i} className="flex gap-3">
              <span className={out.passed ? 'text-state-idle' : 'text-state-failed'}>
                {out.passed ? 'Passed' : 'Failed'}
              </span>
              {out.label}
            </div>
          ))}
        </div>
      ) : null}
    </div>
  );
}
