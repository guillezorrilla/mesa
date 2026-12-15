import { Send } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { cn } from '@/lib/utils';

/** What a worker's composer writes: a message (`mesa send`) or a follow-up task (`mesa worker --follow`). */
export type ComposerKind = 'message' | 'follow';

/** Each kind's words, for a worker titled `title`. */
const WORDS: Record<
  ComposerKind,
  (title: string) => { label: string; placeholder: string; submit: string }
> = {
  message: (title) => ({
    label: `Message for ${title}`,
    placeholder: `Message ${title}`,
    submit: `Send to ${title}`,
  }),
  follow: (title) => ({
    label: `Follow-up for ${title}`,
    placeholder: 'What else it should do',
    submit: `Give ${title} the follow-up`,
  }),
};

/** The composer to one worker, opened by a Crew card's or a chat card's Message, or a Follow up. */
export function WorkerMessageField(props: {
  title: string;
  kind: ComposerKind;
  onSend: (text: string, form: HTMLFormElement) => void;
  className?: string;
}) {
  const words = WORDS[props.kind](props.title);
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
        aria-label={words.label}
        placeholder={words.placeholder}
        rows={2}
        autoFocus
        className="min-h-9 flex-1 resize-y text-xs"
      />
      <Button type="submit" size="sm" aria-label={words.submit}>
        <Send aria-hidden />
      </Button>
    </form>
  );
}
