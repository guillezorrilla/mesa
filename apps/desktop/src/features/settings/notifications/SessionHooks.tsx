import { Plug } from 'lucide-react';
import { warningOf } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { HooksUpdateButton } from '@/features/hooks/HooksUpdateButton';
import { hookAgents, hooksReady } from '@/features/hooks/hookAgents';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { SettingRow } from '../SettingRow';

/** Mesa's hooks in each agent: what lets it tell when a session needs you. */
export function SessionHooks() {
  const hooks = useCommand('hooks.status');
  const run = useRun();
  const { acting, act } = useAct();
  const agents = hooks.data ? hookAgents(hooks.data) : [];
  const ready = hooksReady(hooks.data);
  return (
    <SettingRow
      icon={Plug}
      title="Session hooks"
      description="Installs hooks into coding agents so Mesa can detect when sessions need attention."
      control={
        <HooksUpdateButton needed={hooks.data?.needsUpdate}>
          <Button
            size="sm"
            variant={ready ? 'ghost' : 'secondary'}
            disabled={acting || hooks.busy || !!hooks.error || !hooks.data}
            onClick={() =>
              void act(async () => {
                const result = await run('hooks.install');
                await hooks.refresh();
                return result && warningOf(result);
              })
            }
          >
            {ready ? 'Reinstall' : 'Install hooks'}
          </Button>
        </HooksUpdateButton>
      }
    >
      <span className="flex flex-wrap gap-2">
        {agents.map(({ label, file, current }) => (
          <span
            key={label}
            className={cn(
              'rounded-full px-2 py-0.5 text-xs',
              current ? 'bg-state-idle/15 text-state-idle' : 'bg-accent text-muted-foreground',
            )}
          >
            {label}: {file.stale ? 'outdated' : current ? 'installed' : 'not installed'}
          </span>
        ))}
      </span>
    </SettingRow>
  );
}
