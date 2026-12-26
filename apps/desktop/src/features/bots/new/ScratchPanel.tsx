import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { AvatarButton } from '../avatar/AvatarPicker';
import { GoalField } from './GoalField';
import type { NewBot } from './useNewBot';

/** From scratch: a goal alone is enough; the name and the animal come from it until the person gives their own. */
export function ScratchPanel({ bot }: { bot: NewBot }) {
  const { typed, goal, wrong } = bot;
  return (
    <div className="space-y-6">
      <div className="flex items-start gap-5">
        <AvatarButton avatar={bot.avatar} size={64} onPick={(avatar) => bot.edit({ avatar })} />
        <div className="min-w-0 flex-1 space-y-2">
          <Label htmlFor="new-bot-name">Name</Label>
          <Input
            id="new-bot-name"
            value={typed}
            placeholder="Fills in from the goal if you leave it empty"
            aria-invalid={!!typed.trim() && !!wrong}
            aria-describedby="new-bot-name-note"
            onChange={(event) => bot.edit({ name: event.target.value })}
          />
          <Muted size="xs" id="new-bot-name-note">
            {typed.trim() && wrong ? wrong : goal.trim() || typed.trim() ? `Named ${bot.name}` : ''}
          </Muted>
        </div>
      </div>
      <GoalField
        autoFocus
        rows={4}
        goal={goal}
        placeholder="What should it look after?"
        onGoal={(next) => bot.edit({ goal: next })}
      />
      <Muted>That is all it needs. Tell it the rest in its chat.</Muted>
    </div>
  );
}
