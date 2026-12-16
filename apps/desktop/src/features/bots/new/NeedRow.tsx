import type { BotNeed } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { FolderGit2, type LucideIcon, MessageSquare, Ticket } from 'lucide-react';
import { Muted } from '@/components/Muted';
import { Button } from '@/components/ui/button';
import { useOpenSettings } from '@/features/settings/useOpenSettings';
import type { Bots } from '../useBots';

const ICONS: Record<BotNeed['need'], LucideIcon> = {
  forge: FolderGit2,
  tracker: Ticket,
  slack: MessageSquare,
};

/** Where the app fixes a missing `need` of `project`, and what its link says; none where it cannot. */
function useFix(need: BotNeed, project: string, bots: Bots) {
  const openSettings = useOpenSettings();
  const leave = (go: () => void) => () => {
    bots.openDialog(undefined);
    go();
  };
  if (need.ready || need.need === 'slack' || project === GENERAL_PROJECT) return undefined;
  if (need.need === 'forge') {
    const go = leave(() => bots.openView({ kind: 'prs-setup', project }));
    return { label: `Connect ${need.label}`, go };
  }
  if (!need.connect)
    return {
      label: 'Follow a ticket view',
      go: leave(() => bots.openView({ kind: 'project', name: project })),
    };
  return openSettings
    ? { label: `Connect ${need.label}`, go: leave(() => openSettings('connections')) }
    : undefined;
}

/** One thing a template's bot needs: connected, or why not with the way to fix it. */
export function NeedRow(props: { need: BotNeed; project: string; bots: Bots }) {
  const { need, project } = props;
  const fix = useFix(need, project, props.bots);
  const Icon = ICONS[need.need];
  const needsProject = project === GENERAL_PROJECT && need.need !== 'slack';
  return (
    <li className="flex items-center gap-3 px-3 py-2.5" data-testid="bot-need">
      <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <div className="min-w-0 flex-1">
        <p className="font-medium text-sm">{need.label}</p>
        {!need.ready && (
          <Muted size="xs">
            {needsProject ? 'It works on a project. Pick one below.' : need.why}
          </Muted>
        )}
      </div>
      {need.ready ? (
        <span className="text-state-idle text-xs">Connected</span>
      ) : fix ? (
        <Button type="button" variant="outline" size="sm" onClick={fix.go}>
          {fix.label}
        </Button>
      ) : (
        <span className="text-state-waiting text-xs">
          {needsProject ? 'Pick a project' : 'Not connected'}
        </span>
      )}
    </li>
  );
}
