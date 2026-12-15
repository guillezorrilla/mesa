import { Send } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { cn } from '@/lib/utils';

/**
 * The composer to one worker (`mesa send`), opened by a Crew card's or a chat card's Message; with
 * `follow`, a Follow up's task for it (`mesa worker --follow`).
 */
export function WorkerMessageField(props: {
  title: string;
  follow?: boolean;
  onSend: (text: string, form: HTMLFormElement) => void;
  className?: string;
}) {
  return (
    <form
      className={cn('flex gap-1.5', props.className)}
      onSubmit={(event) => {
        event.preventDefault();
        const text = String(new FormData(event.currentTarget).get('prompt') ?? '');
        if (text.trim()) props.onSend(text, event.currentTarget);
      }}
    >
      <Textarea
        name="prompt"
        aria-label={props.follow ? `Follow-up for ${props.title}` : `Message for ${props.title}`}
        placeholder={props.follow ? 'What else it should do' : `Message ${props.title}`}
        rows={2}
        autoFocus
        className="min-h-9 flex-1 resize-y text-xs"
      />
      <Button
        type="submit"
        size="sm"
        aria-label={props.follow ? `Give ${props.title} the follow-up` : `Send to ${props.title}`}
      >
        <Send aria-hidden />
      </Button>
    </form>
  );
}
