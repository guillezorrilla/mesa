import type { ChatStepLine } from '@mesa/core';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { cn } from '@/lib/utils';
import { useRowChoice } from '../reading/reading';

function formatted(text: string) {
  try {
    return JSON.stringify(JSON.parse(text), null, 2);
  } catch {
    return text;
  }
}

export function ToolDetails({ step }: { step: ChatStepLine }) {
  const [tab, setTab] = useRowChoice<'input' | 'output' | undefined>(`tab:${step.id}`, undefined);
  const [mode, setMode] = useRowChoice<'formatted' | 'raw'>(`mode:${step.id}`, 'formatted');
  const section = tab ?? (step.output ? 'output' : 'input');
  const payload = step[section];
  return (
    <div className="min-w-0 space-y-1.5">
      {step.hunk?.length ? <EditPreview lines={step.hunk} /> : null}
      {(step.input !== undefined || step.output !== undefined) && (
        <>
          <div className="flex flex-wrap items-center justify-between gap-1">
            {step.input !== undefined && step.output !== undefined ? (
              <SegmentedControl
                label="Tool details"
                options={[
                  ['input', 'Input'],
                  ['output', 'Output'],
                ]}
                value={section}
                onChange={setTab}
              />
            ) : (
              <span className="px-1 font-medium">{section === 'input' ? 'Input' : 'Output'}</span>
            )}
            <SegmentedControl
              label="Payload format"
              options={[
                ['formatted', 'Formatted'],
                ['raw', 'Raw'],
              ]}
              value={mode}
              onChange={setMode}
            />
          </div>
          <pre
            className={cn(
              'max-h-72 overflow-auto rounded-md bg-muted p-2 font-mono text-foreground text-xs leading-5',
              mode === 'formatted' && 'whitespace-pre-wrap [overflow-wrap:anywhere]',
            )}
          >
            {payload ? (mode === 'raw' ? payload : formatted(payload)) : 'No output'}
          </pre>
        </>
      )}
    </div>
  );
}

export function EditPreview({ lines }: { lines: string[] }) {
  return (
    <pre className="max-h-72 overflow-auto rounded-md border bg-card py-1 font-mono text-foreground text-xs leading-5">
      {lines.map((line, i) => (
        <span
          // biome-ignore lint/suspicious/noArrayIndexKey: immutable hunk with repeated lines.
          key={i}
          className={cn(
            'block min-w-full w-fit px-2',
            line.startsWith('+') && 'bg-state-idle/10 text-state-idle',
            line.startsWith('-') && 'bg-state-failed/10 text-state-failed',
          )}
        >
          {line}
        </span>
      ))}
    </pre>
  );
}
