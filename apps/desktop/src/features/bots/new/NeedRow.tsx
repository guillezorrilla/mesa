import type { BotNeed } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { FolderGit2, type LucideIcon, MessageSquare, Ticket } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useOpenSettings } from '@/features/settings/useOpenSettings';
import type { Bots } from '../useBots';

const ICONS: Record<BotNeed['need'], LucideIcon> = {
  forge: FolderGit2,
  tracker: Ticket,
  slack: MessageSquare,
};

type FixProps = {
  need: BotNeed;
  project: string;
  bots: Bots;
  /** Closes New bot, as the fix is on another screen. */
  onLeave: () => void;
};

/** Where the app fixes a missing `need` of `project`, and what its link says; none where it cannot. */
function useFix(props: FixProps) {
  const { need, project, bots } = props;
  const openSettings = useOpenSettings();
  const leave = (go: () => void) => () => {
    props.onLeave();
    go();
  };
  if (need.ready || need.need === 'slack' || (project === GENERAL_PROJECT && !need.connect))
    return undefined;
  if (need.need === 'forge') {
    const go = leave(() => bots.openView({ kind: 'prs-setup', project }));
    return { label: `Connect ${need.label}`, go };
  }
  if (!need.connect)
    return {
      label: 'Follow a ticket view',
      go: leave(() => bots.openView({ kind: 'tasks' })),
    };
  return openSettings
    ? { label: `Connect ${need.label}`, go: leave(() => openSettings('connections')) }
    : undefined;
}

/** Goes to where a missing need is connected; nothing where the app cannot. */
export function ConnectNeed(props: FixProps) {
  const fix = useFix(props);
  return fix ? (
    <Button type="button" size="sm" variant="outline" onClick={fix.go}>
      {fix.label}
    </Button>
  ) : null;
}

/** One thing a template's bot needs: connected, or why not. */
export function NeedRow({ need, project }: { need: BotNeed; project: string }) {
  const Icon = ICONS[need.need];
  const needsProject = project === GENERAL_PROJECT && need.need === 'forge';
  return (
    <li className="flex items-center gap-3 px-3 py-2.5" data-testid="bot-need">
      <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <div className="min-w-0 flex-1">
        <p className="font-medium text-sm">{need.label}</p>
        {!need.ready && (
          <Muted size="xs">
            {needsProject
              ? 'Choose a project in the Project field below to check its connection.'
              : need.why}
          </Muted>
        )}
      </div>
      {need.ready ? (
        <span className="text-state-idle text-xs">Connected</span>
      ) : (
        <span className="text-state-waiting text-xs">
          {needsProject ? 'Pick a project' : 'Not connected'}
        </span>
      )}
    </li>
  );
}
