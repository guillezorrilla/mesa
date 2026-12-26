import { CircleCheck, RefreshCw, TriangleAlert } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import type { Automations } from '../useAutomations';

export function BackgroundRuns({ scheduler, refresh }: Automations) {
  const run = useRun();
  const { act, acting } = useAct();
  const { data, missing } = scheduler;
  if (!data) return null;
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button size="sm" variant="ghost">
          {missing ? (
            <TriangleAlert className="text-state-waiting" />
          ) : (
            <CircleCheck className="text-state-idle" />
          )}
          {missing ?? 'Background runs on'}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="space-y-3 text-sm">
        <p>
          {missing ??
            (data.worker
              ? 'An automation is running.'
              : 'Mesa checks for triggers every 30 seconds, even when the app is closed.')}
        </p>
        {data.installed && (
          <p>Uninstalling stops background runs for all rules and bots in this profile.</p>
        )}
        <div className="flex items-center justify-between">
          <IconButton label="Refresh status" icon={RefreshCw} onClick={refresh} />
          {data.installed && (
            <Button
              size="sm"
              variant="outline"
              disabled={acting}
              onClick={() =>
                void act(async () => {
                  if (await run('automations.uninstall')) refresh();
                  return undefined;
                })
              }
            >
              Uninstall scheduler
            </Button>
          )}
        </div>
      </PopoverContent>
    </Popover>
  );
}
