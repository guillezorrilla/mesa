import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { useKept } from '@/lib/keptValue';

/** Writes a comment on a ticket, as the person. What is typed is kept until its tracker takes it. */
export function CommentBox(props: {
  /** The ticket's short key. */
  on: string;
  /** Names the ticket's kept draft. */
  draft: string;
  busy: boolean;
  /** Resolves whether it was added. */
  onComment: (text: string) => Promise<boolean>;
}) {
  const [text = '', setText] = useKept(`mesa.ticket.comment.${props.draft}`);
  const ready = text.trim() !== '' && !props.busy;
  const send = async () => {
    if (ready && (await props.onComment(text.trim()))) setText(undefined);
  };
  return (
    <form
      className="grid gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        void send();
      }}
    >
      <Textarea
        aria-label="Comment"
        placeholder={`Add a comment on ${props.on}`}
        value={text}
        readOnly={props.busy}
        onChange={(event) => setText(event.target.value || undefined)}
        onKeyDown={(event) => {
          if (event.key !== 'Enter' || !(event.metaKey || event.ctrlKey)) return;
          event.preventDefault();
          void send();
        }}
      />
      <Button
        type="submit"
        variant="outline"
        size="sm"
        className="justify-self-end"
        disabled={!ready}
      >
        Comment
      </Button>
    </form>
  );
}
