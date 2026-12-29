import type { Check, DoctorReport } from '@mesa/core';
import { AGENT_EXECUTABLES, counted } from '@mesa/core/browser';
import {
  BookOpenCheck,
  CircleCheck,
  FolderGit2,
  GitBranch,
  Sparkles,
  SquareTerminal,
  TriangleAlert,
  Wrench,
} from 'lucide-react';
import { Notice } from '@/components/status/Notice';
import { Button } from '@/components/ui/button';
import { useOpenSettings } from '@/features/settings/useOpenSettings';
import { InstallButton } from './InstallButton';
import { StopServersButton } from './StopServersButton';

const icons = { tmux: SquareTerminal, gh: FolderGit2, git: GitBranch, vault: BookOpenCheck };
const labels = { tmux: 'tmux', gh: 'GitHub CLI', git: 'Git', vault: 'Vault' };
const agents = new Set<string>(Object.values(AGENT_EXECUTABLES));
function visible(check: Check, hasHooks: boolean) {
  if (agents.has(check.name)) return false;
  if (hasHooks && check.name.startsWith('codex hooks ')) return false;
  return (
    !check.ok ||
    !!check.install ||
    !!check.stoppable ||
    check.name in icons ||
    check.name === 'decisions'
  );
}

export function DoctorChecksPanel({
  report,
  onInstalled,
  sessions,
  hasHooks,
}: {
  report: DoctorReport;
  onInstalled: () => Promise<void>;
  sessions?: number;
  hasHooks: boolean;
}) {
  const openSettings = useOpenSettings();
  const leftover = report.checks.find((c) => c.stoppable);
  const checks = report.checks.filter((c) => visible(c, hasHooks));
  const tmux = checks.some((c) => c.name === 'tmux');
  const stop = leftover && (
    <Notice
      tone="warning"
      title="Deleted profiles still have tmux servers"
      className="my-2"
      action={<StopServersButton onStopped={onInstalled} />}
    >
      {leftover.hint}
    </Notice>
  );
  return (
    <section className="space-y-3">
      <h2 className="font-semibold">System checks</h2>
      {!report.healthy && (
        <Notice title={<span data-testid="doctor-summary">{report.summary}</span>} />
      )}
      <ul className="divide-y border-y">
        {checks.map((c) => {
          if (c.stoppable && tmux) return null;
          const key = c.name as keyof typeof icons;
          const Icon = icons[key] ?? Wrench;
          return (
            <li
              key={c.name}
              data-status={c.status}
              data-testid="doctor-row"
              className="px-2 py-3 text-sm"
            >
              {c.stoppable ? (
                stop
              ) : (
                <div className="flex items-center gap-3">
                  <Icon aria-hidden className="size-5 shrink-0 text-muted-foreground" />
                  <div className="min-w-0 flex-1 wrap-anywhere">
                    <p className="font-medium">{labels[key] ?? c.name}</p>
                    {c.name === 'tmux' && sessions !== undefined && (
                      <p className="text-[13px] text-muted-foreground">
                        {counted(sessions, 'session')} running
                      </p>
                    )}
                    {c.hint && <p className="text-[13px] text-muted-foreground">{c.hint}</p>}
                    {c.install && <InstallButton name={c.name} onInstalled={onInstalled} />}
                  </div>
                  {c.version && (
                    <span className="text-muted-foreground text-[13px]">{c.version}</span>
                  )}
                  {c.name === 'decisions' && c.version === 'rules' && openSettings && (
                    <Button size="sm" variant="secondary" onClick={() => openSettings('decisions')}>
                      <Sparkles aria-hidden /> Set up
                    </Button>
                  )}
                  {c.ok ? (
                    <CircleCheck aria-label="Passed" className="size-4 shrink-0 text-state-idle" />
                  ) : (
                    <TriangleAlert
                      aria-label={c.status}
                      className={
                        c.status === 'fail'
                          ? 'size-4 text-state-failed'
                          : 'size-4 text-state-waiting'
                      }
                    />
                  )}
                </div>
              )}
              {c.name === 'tmux' && stop}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
