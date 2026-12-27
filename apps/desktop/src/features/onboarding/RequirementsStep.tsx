import type { DoctorReport } from '@mesa/core';
import { AGENT_EXECUTABLES, AGENT_LABELS, AGENT_NAMES } from '@mesa/core/browser';
import { RefreshCw } from 'lucide-react';
import { warningOf } from '@/components/status/Toast';
import { Working } from '@/components/status/Working';
import { StepLine } from '@/components/steps/StepLine';
import { Button } from '@/components/ui/button';
import { InstallButton } from '@/features/doctor/InstallButton';
import { HooksUpdateButton } from '@/features/hooks/HooksUpdateButton';
import { hooksReady } from '@/features/hooks/hookAgents';
import { useAct } from '@/lib/calls/useAct';
import { type CommandState, useCommand, useRun } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';

/** The doctor rows a session needs, by their executable, and what each is called here. */
const NEEDED: readonly (readonly [check: string, title: string])[] = [
  ['tmux', 'tmux'],
  ...AGENT_NAMES.map((agent) => [AGENT_EXECUTABLES[agent], AGENT_LABELS[agent]] as const),
];

/**
 * What sessions need: tmux and an agent, each installable here, then Mesa's hooks, which the
 * person installs with a click since they change the agents' own settings. Skip leaves
 * the hooks for Settings.
 */
export function RequirementsStep(props: {
  doctor: CommandState<DoctorReport>;
  onNext: () => void;
}) {
  const { doctor } = props;
  const hooks = useCommand('hooks.status');
  const run = useRun();
  const { acting, act } = useAct();
  const rows = NEEDED.flatMap(([name, title]) => {
    const check = doctor.data?.checks.find((c) => c.name === name);
    return check ? [{ check, title }] : [];
  });
  const anAgent = rows.some(({ check }) => check.name !== 'tmux' && check.ok);
  const ready = hooksReady(hooks.data);
  const healthy = doctor.data?.healthy ?? false;
  const install = () =>
    act(async () => {
      const result = await run('hooks.install');
      // The doctor's hook rows, and Notifications' notice from them, change too.
      await Promise.all([hooks.refresh(), doctor.refresh()]);
      return result && warningOf(result);
    });
  return (
    <div className="space-y-4">
      {!doctor.data && doctor.busy && <Working>Looking at what this Mac has.</Working>}
      <ul className="space-y-3">
        {rows.map(({ check, title }) => (
          <StepLine
            key={check.name}
            state={check.ok ? 'done' : 'todo'}
            title={title}
            line={
              check.ok
                ? check.version
                : check.name !== 'tmux' && anAgent
                  ? 'Optional. You can add it later.'
                  : check.hint
            }
            action={
              !check.ok &&
              check.install && (
                <InstallButton
                  name={check.name}
                  optional={check.name !== 'tmux' && anAgent}
                  onInstalled={doctor.refresh}
                />
              )
            }
          />
        ))}
        <StepLine
          state={ready ? 'done' : 'todo'}
          title="Session hooks"
          line={
            !ready &&
            "Adds status hooks to your agents' settings, so Mesa knows when a session needs you."
          }
          action={
            <HooksUpdateButton needed={hooks.data?.needsUpdate}>
              {!ready && (
                <Button
                  size="sm"
                  data-testid="onboarding-install-hooks"
                  disabled={acting || hooks.busy || !!hooks.error || !hooks.data}
                  onClick={() => void install()}
                >
                  Install hooks
                </Button>
              )}
            </HooksUpdateButton>
          }
        />
      </ul>
      <div className="flex items-center justify-end gap-2">
        <Button
          variant="ghost"
          className="mr-auto -ml-3"
          data-testid="onboarding-recheck"
          disabled={doctor.busy}
          onClick={() => void Promise.all([hooks.refreshEverywhere(), doctor.refresh()])}
        >
          <RefreshCw
            aria-hidden
            className={cn(doctor.busy && 'animate-spin motion-reduce:animate-none')}
          />
          {doctor.busy ? 'Checking...' : 'Check again'}
        </Button>
        {healthy && !ready && (
          <Button variant="ghost" data-testid="onboarding-skip-hooks" onClick={props.onNext}>
            Skip
          </Button>
        )}
        <Button
          data-testid="onboarding-continue"
          disabled={!healthy || !ready}
          onClick={props.onNext}
        >
          Continue
        </Button>
      </div>
    </div>
  );
}
