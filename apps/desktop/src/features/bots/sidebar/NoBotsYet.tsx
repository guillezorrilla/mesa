import { Plus } from 'lucide-react';
import { SchedulerStep } from '@/features/automations/SchedulerStep';
import { useScheduler } from '@/features/automations/useScheduler';
import { useOptional } from '@/lib/useCommand';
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
  const templates = useOptional('bots.templates', {}).data?.templates ?? [];
  const shown = SHOWN.flatMap((id) => templates.find((each) => each.id === id) ?? []);
  if (!shown.length) return <SchedulerStep scheduler={scheduler} className="mb-2" />;
  return (
    <div className="space-y-1 pb-2">
      <SchedulerStep scheduler={scheduler} className="mb-2" />
      {shown.map(({ id, name, pitch, avatar }) => (
        <button
          key={id}
          type="button"
          data-testid="starter-bot"
          aria-label={`New bot: ${name}`}
          title={pitch}
          onClick={() => bots.openDialog({ kind: 'new', template: id })}
          className="flex w-full items-center gap-2.5 rounded-md border border-dashed px-2 py-1 text-left text-sm outline-none hover:bg-accent/60 focus-visible:ring-[3px] focus-visible:ring-ring/50"
        >
          <BotAvatar avatar={avatar ?? DEFAULT_AVATAR} size={24} />
          <span className="min-w-0 flex-1 truncate">{name}</span>
          <Plus aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
        </button>
      ))}
      <button
        type="button"
        onClick={() => bots.openDialog({ kind: 'new' })}
        className="rounded-sm px-2 py-1 text-muted-foreground text-xs outline-none hover:text-foreground hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/50"
      >
        All templates
      </button>
    </div>
  );
}
