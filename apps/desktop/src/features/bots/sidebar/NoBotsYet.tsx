import { Plus } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { SchedulerStep } from '@/features/automations/scheduler/SchedulerStep';
import { useScheduler } from '@/features/automations/scheduler/useScheduler';
import { useCommand, useOptional } from '@/lib/calls/useCommand';
import { useKept } from '@/lib/keptValue';
import { LiveActions } from '@/lib/place/LiveActions';
import { DEFAULT_AVATAR } from '../avatar/avatarId';
import { BotAvatar } from '../avatar/BotAvatar';
import type { Bots } from '../useBots';

/** The templates a profile with no bots sees in the sidebar. */
const SHOWN = ['ci-failures', 'pr-review'];

/**
 * In the place of the bots there are not yet: the scheduler they need, and two to start from, each
 * opening New bot on it.
 */
export function NoBotsYet({ bots }: { bots: Bots }) {
  const scheduler = useScheduler();
  const [closed, setClosed] = useKept('mesa.schedulerReminder');
  // Before the profile is made, its setup comes first.
  const setUp = !!useCommand('config.get').data;
  const templates = useOptional('bots.templates', {}).data?.templates ?? [];
  const shown = SHOWN.flatMap((id) => templates.find((each) => each.id === id) ?? []);
  // Only a reminder here: New bot, a bot's panel and Automations ask for it where it is needed.
  const reminder = setUp && !closed && (
    <SchedulerStep scheduler={scheduler} className="mb-2" onClose={() => setClosed('closed')} />
  );
  if (bots.off)
    return (
      <Muted size="xs" className="px-2 pb-2">
        {bots.off}
      </Muted>
    );
  if (!shown.length) return reminder;
  return (
    <LiveActions>
      <div className="space-y-1 pb-2">
        {reminder}
        {shown.map(({ id, name, pitch, avatar }) => (
          <button
            key={id}
            type="button"
            data-testid="starter-bot"
            aria-label={`New bot: ${name}`}
            title={pitch}
            onClick={() => bots.openDialog({ kind: 'new', template: id })}
            className="flex w-full items-center gap-2.5 rounded-md border border-dashed px-2 py-1 text-left text-sm outline-none hover:bg-accent/60 focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50"
          >
            <BotAvatar avatar={avatar ?? DEFAULT_AVATAR} size={24} />
            <span className="min-w-0 flex-1 truncate">{name}</span>
            <Plus aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
          </button>
        ))}
        <button
          type="button"
          onClick={() => bots.openDialog({ kind: 'new' })}
          className="rounded-sm px-2 py-1 text-muted-foreground text-xs outline-none hover:text-foreground hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50"
        >
          All templates
        </button>
      </div>
    </LiveActions>
  );
}
