import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';

/** Writes a comment on a ticket, as the person; one its tracker refuses stays in the box. */
export function CommentBox(props: {
  /** The ticket's short key. */
  on: string;
  busy: boolean;
  /** Resolves whether it was added. */
  onComment: (text: string) => Promise<boolean>;
}) {
  const [text, setText] = useState('');
  const ready = text.trim() !== '' && !props.busy;
  const send = async () => {
    if (ready && (await props.onComment(text.trim()))) setText('');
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
        onChange={(event) => setText(event.target.value)}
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
