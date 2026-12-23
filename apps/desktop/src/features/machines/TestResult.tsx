import type { MachineTest } from '@mesa/core';
import { CircleCheck, TriangleAlert } from 'lucide-react';
import { Muted } from '@/components/text/Muted';

/** What a test found; nothing yet while it runs. */
export function TestResult({ test }: { test: MachineTest | undefined }) {
  if (!test) return <Muted role="status">Trying it.</Muted>;
  return (
    <p role="status" data-testid="machine-test" className="flex gap-2 text-sm">
      {test.ok ? (
        <CircleCheck aria-hidden className="mt-0.5 size-4 shrink-0 text-state-idle" />
      ) : (
        <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
      )}
      <span className="min-w-0 [overflow-wrap:anywhere]">{test.message}</span>
    </p>
  );
}
