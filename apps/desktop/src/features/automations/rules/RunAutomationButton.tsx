import type { ListedAutomation } from '@mesa/core';
import { Play } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

export function RunAutomationButton({
  rule,
  disabled,
  onChanged,
}: {
  rule: ListedAutomation;
  disabled: boolean;
  onChanged: () => void;
}) {
  const { monitorStats: _stats, ...definition } = rule;
  const { name } = definition;
  const run = useRun();
  const { act, acting } = useAct();
  const [pending, setPending] = useState<{ revision: string; target: string | null }>();
  const start = async (revision: string, yes: boolean) => {
    const result = await run('automations.run', { name, revision, yes });
    setPending(undefined);
    onChanged();
    if (result) return { text: 'Automation started', tone: 'confirmation' as const };
  };
  const plan = () =>
    act(async () => {
      const result = await run('automations.plan', { name });
      if (!result) return;
      if (JSON.stringify(result.rule) !== JSON.stringify(definition)) {
        onChanged();
        return { text: 'This rule changed. Review it before running it.', tone: 'alert' };
      }
      if ('reason' in result) return { text: result.reason, tone: 'alert' };
      if (!result.ask) return start(result.revision, false);
      setPending(result);
    });
  return (
    <>
      <Button
        type="button"
        size="sm"
        variant="outline"
        disabled={disabled || acting}
        onClick={plan}
      >
        <Play /> Run now
      </Button>
      {pending && (
        <ActionDialog
          testId="automation-run"
          title={`Run ${name} now?`}
          description={
            pending.target
              ? `This will run on ${pending.target}.`
              : 'This rule needs your approval before it runs.'
          }
          submit={{ label: 'Run now', testId: 'confirm-automation-run', disabled: acting }}
          onSubmit={() => void act(() => start(pending.revision, true))}
          onCancel={() => setPending(undefined)}
        />
      )}
    </>
  );
}
