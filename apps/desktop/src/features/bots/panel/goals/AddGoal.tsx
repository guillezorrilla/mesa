import { Plus } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

/** Gives the bot another goal, in words. */
export function AddGoal({ bot, onChanged }: { bot: string; onChanged: () => Promise<void> }) {
  const run = useRun();
  const { act, acting } = useAct();
  const [text, setText] = useState<string>();
  if (text === undefined)
    return (
      <Button size="sm" variant="ghost" onClick={() => setText('')}>
        <Plus aria-hidden /> Add a goal
      </Button>
    );
  return (
    <form
      aria-label="Add a goal"
      className="space-y-3 rounded-lg border border-primary p-3.5"
      onSubmit={(event) => {
        event.preventDefault();
        void act(async () => {
          if (!(await run('bots.goalAdd', { name: bot, text: text.trim() }))) return undefined;
          await onChanged();
          setText(undefined);
          return undefined;
        });
      }}
    >
      <Textarea
        autoFocus
        rows={2}
        aria-label="Goal"
        placeholder="What should it work toward?"
        value={text}
        onChange={({ target }) => setText(target.value)}
      />
      <div className="flex justify-end gap-2">
        <Button type="button" size="sm" variant="ghost" onClick={() => setText(undefined)}>
          Cancel
        </Button>
        <Button type="submit" size="sm" disabled={acting || !text.trim()}>
          Add goal
        </Button>
      </div>
    </form>
  );
}
