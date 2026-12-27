import { Goal, X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { GoalField } from '@/features/bots/new/GoalField';
import type { useChatGoal } from './useChatGoal';

type Control = ReturnType<typeof useChatGoal>;
export function GoalPopover({ control: g }: { control: Control }) {
  const finished = g.goal?.cycles && g.goal.sent >= g.goal.cycles;
  return (
    <Popover open={g.open} onOpenChange={g.setOpen}>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          aria-label="Set a goal"
          title="Set a goal"
          className="gap-1 px-2 text-xs"
        >
          <Goal />
          {g.goal && `Goal · ${g.running ? 'Active' : finished ? 'Done' : 'Paused'}`}
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="start"
        side="top"
        sideOffset={10}
        className="max-h-[var(--radix-popover-content-available-height)] w-96 max-w-[95vw] overflow-auto rounded-xl"
      >
        <GoalForm control={g} />
      </PopoverContent>
    </Popover>
  );
}

function GoalForm({ control: g }: { control: Control }) {
  const [text, change] = useState(g.goal?.text ?? '');
  const [delay, wait] = useState(String(g.goal?.delay ?? 60));
  const [cycles, limit] = useState(String(g.goal?.cycles ?? 5));
  const [now, first] = useState(!g.goal);
  const done = Boolean(g.goal?.cycles && g.goal.sent >= g.goal.cycles);
  const sent = done ? 0 : (g.goal?.sent ?? 0);
  return (
    <form
      className="space-y-3 text-sm"
      onSubmit={(e) => {
        e.preventDefault();
        e.stopPropagation();
        if (text.trim())
          g.start({ text: text.trim(), delay: Number(delay), cycles: Number(cycles), sent }, now);
      }}
    >
      <div className="flex items-center gap-2 font-medium">
        <Goal className="size-4" />
        {g.goal ? 'Session goal' : 'Set a goal'}
        <IconButton
          className="ml-auto"
          icon={X}
          label="Close goal"
          onClick={() => g.setOpen(false)}
        />
      </div>
      <Muted>Send this reminder when the agent is idle. Leaving this chat pauses the goal.</Muted>
      <GoalField
        goal={text}
        onGoal={change}
        rows={4}
        placeholder="What should the agent accomplish?"
      />
      <div className="grid grid-cols-2 gap-3 text-xs">
        <label htmlFor="idle-delay">
          Idle time (seconds)
          <Input
            id="idle-delay"
            type="number"
            required
            min={15}
            max={86400}
            value={delay}
            onChange={(e) => wait(e.target.value)}
          />
        </label>
        <label htmlFor="goal-cycles">
          Max cycles
          <Input
            id="goal-cycles"
            type="number"
            required
            min={0}
            value={cycles}
            onChange={(e) => limit(e.target.value)}
          />
        </label>
      </div>
      <Muted size="xs">
        {g.goal?.sent ?? 0} sent · {cycles === '0' ? 'No cycle limit' : `Up to ${cycles} reminders`}
      </Muted>
      {!g.goal && (
        <label htmlFor="goal-now" className="flex items-center gap-2">
          <Checkbox
            id="goal-now"
            checked={now}
            onCheckedChange={(checked) => first(checked === true)}
          />
          Run the first cycle now
        </label>
      )}
      <div className="flex justify-end gap-2">
        {g.goal && (
          <Button type="button" variant="ghost" className="mr-auto" onClick={g.stop}>
            Stop
          </Button>
        )}
        <Button
          type="button"
          variant="outline"
          onClick={g.running ? g.pause : () => g.setOpen(false)}
        >
          {g.running ? 'Pause' : 'Close'}
        </Button>
        <Button
          type="submit"
          disabled={
            g.sending ||
            !text.trim() ||
            text.trimStart().startsWith('/') ||
            Boolean(Number(cycles) && Number(cycles) <= sent)
          }
        >
          {g.running ? 'Save changes' : done ? 'Restart goal' : g.goal ? 'Resume' : 'Start goal'}
        </Button>
      </div>
    </form>
  );
}
