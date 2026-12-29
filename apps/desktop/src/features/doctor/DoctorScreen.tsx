import type { DoctorReport } from '@mesa/core';
import { RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
import { RetryAlert } from '@/components/status/RetryAlert';
import { warningOf } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { HooksUpdateDialog } from '@/features/hooks/HooksUpdateDialog';
import { useAct } from '@/lib/calls/useAct';
import { type CommandState, useCommand, useRun } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { AgentChecks } from './AgentChecks';
import { DoctorChecksPanel } from './DoctorChecksPanel';

export function DoctorScreen({ doctor }: { doctor: CommandState<DoctorReport> }) {
  const { data, busy, refresh } = doctor;
  const windows = useCommand('windows.list');
  const hooks = useCommand('hooks.status');
  const [updating, setUpdating] = useState(false);
  const files = hooks.data;
  const installed =
    files?.installed &&
    files.codex?.installed !== false &&
    files.antigravity?.installed !== false &&
    files.codex?.rules !== false &&
    !files.antigravityMounts?.left;
  const run = useRun();
  const { acting, act } = useAct();
  const change = () =>
    act(async () => {
      const changed = await run(installed ? 'hooks.uninstall' : 'hooks.install');
      if (!changed) return undefined;
      await Promise.all([hooks.refreshEverywhere(), refresh()]);
      return warningOf(changed);
    });
  const checking = busy || windows.busy || hooks.busy;
  const recheck = async () => {
    await Promise.all([refresh(), hooks.refreshEverywhere(), windows.refresh()]);
  };
  const attention = files?.needsUpdate || hooks.error || data?.checks.some((check) => !check.ok);
  return (
    <section data-testid="doctor-panel" className="mx-auto max-w-[880px] space-y-7 pb-8">
      {updating && <HooksUpdateDialog onClose={() => setUpdating(false)} onRecheck={refresh} />}
      <PageHeader
        title="Doctor"
        description={
          checking
            ? 'Checking your setup…'
            : doctor.error
              ? 'Check failed'
              : attention
                ? 'Needs attention'
                : data?.healthy
                  ? 'Ready for sessions'
                  : undefined
        }
      >
        <Button
          size="sm"
          variant="outline"
          data-testid="doctor-recheck"
          onClick={recheck}
          disabled={checking || acting}
        >
          <RefreshCw aria-hidden className={cn(checking && 'animate-spin')} />
          {checking ? 'Checking...' : 'Recheck'}
        </Button>
      </PageHeader>
      {doctor.error && (
        <RetryAlert
          title="Could not check your setup"
          message={doctor.error.message}
          onRetry={recheck}
        />
      )}
      <section aria-label="Coding agents">
        <div className="flex items-center justify-between gap-3 mb-2">
          <h2 className="font-semibold">Coding agents</h2>
          {files &&
            !hooks.error &&
            (files.needsUpdate ? (
              <Button
                size="sm"
                data-testid="doctor-update-hooks"
                disabled={checking || acting}
                onClick={() => setUpdating(true)}
              >
                Update hooks
              </Button>
            ) : (
              <Button
                size="sm"
                variant={installed ? 'ghost' : 'default'}
                data-testid={installed ? 'hooks-uninstall' : 'hooks-install'}
                disabled={checking || acting}
                onClick={change}
              >
                {installed ? 'Uninstall hooks' : 'Install hooks'}
              </Button>
            ))}
        </div>
        {hooks.error && (
          <RetryAlert
            title="Could not check hooks"
            message={hooks.error.message}
            onRetry={recheck}
          />
        )}
        {data && (
          <AgentChecks
            report={data}
            hooks={hooks.error ? undefined : files}
            onInstalled={recheck}
          />
        )}
      </section>
      {data && (
        <DoctorChecksPanel
          hasHooks={!!files && !hooks.error}
          report={data}
          onInstalled={recheck}
          sessions={windows.error ? undefined : windows.data?.filter((w) => !w.dead).length}
        />
      )}
    </section>
  );
}
