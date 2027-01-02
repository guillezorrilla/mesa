import { Send } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { botLabel } from '../../botName';
import type { BotWork } from '../useBotWork';

/** What the person says on an item: kept with it, and told to its bot. Refused, it stays typed here. */
export function CommentBox({ work, id }: { work: BotWork; id: string }) {
  const run = useRun();
  const { act, acting } = useAct();
  const [text, setText] = useState('');
  const label = botLabel(work.bot.name);
  const send = () =>
    void act(async () => {
      if (!text.trim()) return undefined;
      const said = await run('bots.itemComment', { id, text });
      if (!said) return undefined;
      // What was typed meanwhile is the next comment.
      setText((now) => (now === text ? '' : now));
      await work.refresh();
      if (said.warning) return { text: said.warning, tone: 'alert' };
      if (said.comment.waiting === 'paused')
        return { text: `${label} gets your comment when it resumes.`, tone: 'confirmation' };
      return undefined;
    });
  return (
    <form
      className="flex shrink-0 items-end gap-2 border-t p-3"
      onSubmit={(event) => {
        event.preventDefault();
        send();
      }}
    >
      <Textarea
        aria-label="Comment"
        placeholder={`Comment to ${label}`}
        rows={1}
        className="max-h-40 min-h-9 resize-none py-1.5"
        value={text}
        maxLength={4000}
        onChange={({ target }) => setText(target.value)}
        onKeyDown={(event) => {
          // An input method's Enter takes its word, and sends nothing.
          if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          send();
        }}
      />
      <Button type="submit" size="sm" disabled={acting || !text.trim()}>
        <Send aria-hidden /> Send
      </Button>
    </form>
  );
}
