import type { Config, ProjectRow, TreeRow } from '@mesa/core';
import { useLibraryTaking } from '@/features/library/useLibraryTaking';
import { useKeepAwake } from '@/features/sessions/awake/useKeepAwake';
import { useSleepIdle } from '@/features/sessions/awake/useSleepIdle';
import { type IdleDeliveryCommand, useIdleDelivery } from '@/features/sessions/useIdleDelivery';
import { usePlanLimits } from '@/features/usage/limits/usePlanLimits';
import { useCostAlerts } from '@/features/usage/spend/useCostAlerts';
import { useUsagePolling } from '@/features/usage/useUsagePolling';
import { cleanupIsOn, useCleanupPass } from '@/features/worktrees/cleanup/useCleanupPass';
import { openWorktrees, useWorktreeVisits } from '@/features/worktrees/cleanup/useWorktreeVisits';
import type { WorkspaceView } from '@/lib/window/workspaceView';

/** How often the app reads the plan limits, which also raises their Inbox notice. */
const PLAN_LIMITS_EVERY_MS = 120_000;

/**
 * What the app does by itself while it is open: reads usage and limits, delivers what waits for an
 * idle session, keeps the Mac awake, lets idle sessions sleep and cleans worktrees up.
 */
export function useBackgroundWork(props: {
  config: Config | undefined;
  projects: ProjectRow[] | undefined;
  sessions: TreeRow[];
  view: WorkspaceView;
  /** Whether anything is sent to a session: not while a sign-in is needed. */
  sends: boolean;
  navigateLatest: (view: WorkspaceView) => void;
}) {
  const { config, projects, sessions, view, sends, navigateLatest } = props;
  useCostAlerts(navigateLatest);
  // Read with the bar hidden too, so a limit at its warning percent still reaches the Inbox.
  const planLimits = usePlanLimits(PLAN_LIMITS_EVERY_MS);
  useUsagePolling(planLimits.reload);
  useLibraryTaking();
  const delivery: IdleDeliveryCommand[] = [];
  // Nothing is sent to a session meanwhile, so what waits is kept.
  if (sends && config?.sessions?.prEvents) delivery.push('prEvents.deliver');
  if (sends && config?.sessions?.childReports) delivery.push('reports.deliver');
  if (sends && config?.sessions?.continueAfterLimit) delivery.push('sessions.continueLimited');
  useIdleDelivery(delivery, sessions);
  const awake = useKeepAwake(config?.sessions?.keepAwake, sessions);
  useSleepIdle(view, config?.sessions?.sleepAfterMinutes, config?.sessions?.workerSleepMinutes);
  useCleanupPass(cleanupIsOn(config, projects));
  useWorktreeVisits(openWorktrees(view, sessions));
  return { planLimits, awake };
}
