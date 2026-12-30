import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import type { useAutomation } from './useAutomation';

const words = {
  capture: ['Waiting for a webhook...', 'Cancel capture'],
  diagnose: ['Asking agent...', 'Cancel task'],
  other: ['Updating local automation...', 'Cancel run'],
};

/** What is running now, with its cancel when it can be stopped. */
export function OperationStatus({
  operation,
}: {
  operation: ReturnType<typeof useAutomation>['check' | 'manual'];
}) {
  const { pending, task, stopping, cancel } = operation;
  if (!pending) return null;
  const [working, stop] = words[task === 'capture' || task === 'diagnose' ? task : 'other'];
  return (
    <div className="flex items-center justify-between gap-2">
      <Working>{working}</Working>
      {task && (
        <Button size="sm" variant="outline" disabled={stopping} onClick={cancel}>
          {stopping ? 'Cancelling...' : stop}
        </Button>
      )}
    </div>
  );
}
