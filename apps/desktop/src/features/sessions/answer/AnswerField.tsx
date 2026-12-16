import { Send } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

/** A typed answer and its Send, which waits for `onAnswer`. */
export function AnswerField(props: {
  /** The box's accessible name. */
  label: string;
  placeholder?: string;
  autoFocus?: boolean;
  onAnswer: (answer: string) => Promise<unknown>;
}) {
  const [answer, setAnswer] = useState('');
  const [sending, setSending] = useState(false);
  return (
    <form
      className="flex gap-1"
      onSubmit={(event) => {
        event.preventDefault();
        setSending(true);
        void props.onAnswer(answer).finally(() => setSending(false));
      }}
    >
      <Input
        aria-label={props.label}
        placeholder={props.placeholder}
        autoFocus={props.autoFocus}
        value={answer}
        onChange={(event) => setAnswer(event.target.value)}
      />
      <Button type="submit" size="sm" disabled={sending || !answer.trim()}>
        <Send aria-hidden /> Send
      </Button>
    </form>
  );
}
