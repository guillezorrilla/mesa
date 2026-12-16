import { Bot as BotIcon, Plus } from 'lucide-react';
import { IconButton } from '@/components/IconButton';
import { SidebarGroup } from '@/features/sidebar/SidebarGroup';
import type { WorkspaceView } from '@/lib/workspaceView';
import { BotAvatar } from '../avatar/BotAvatar';
import { useBotsContext } from '../useBots';
import { BotRow } from './BotRow';

/** How many avatars the folded group shows; the rest are a number. */
const FOLDED = 4;

/** The Sessions tab's Bots: each bot's row, or while folded the first avatars; New bot is always there. */
export function BotsGroup({ view }: { view: WorkspaceView }) {
  const bots = useBotsContext();
  if (!bots) return null;
  const all = bots.bots ?? [];
  const open = view.kind === 'session' ? bots.ofSession(view.id) : undefined;
  return (
    <SidebarGroup
      name="Bots"
      icon={BotIcon}
      folded={
        all.length > 0 && (
          <span className="flex items-center gap-1.5">
            {all.slice(0, FOLDED).map((bot) => (
              <BotAvatar key={bot.id} avatar={bot.avatar} size={24} />
            ))}
            {all.length > FOLDED && (
              <span className="text-muted-foreground text-xs">+{all.length - FOLDED}</span>
            )}
          </span>
        )
      }
      actions={() => (
        <IconButton
          label="New bot"
          icon={Plus}
          size="icon-xs"
          onClick={() => bots.openDialog({ kind: 'new' })}
        />
      )}
    >
      {all.length > 0 && (
        <ul aria-label="Bots" className="space-y-0.5 pb-2">
          {all.map((bot) => (
            <BotRow key={bot.id} bot={bot} bots={bots} selected={open?.id === bot.id} />
          ))}
        </ul>
      )}
    </SidebarGroup>
  );
}
