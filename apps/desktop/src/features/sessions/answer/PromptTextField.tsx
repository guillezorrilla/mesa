import { Send } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useAnswerDraft } from './answerDraft';

/**
 * A typed answer to the prompt `to` when it takes one, `hint` saying what it is; Send gives it. It is
 * kept until the prompt has its answer (usePendingPrompt).
 */
export function PromptTextField(props: {
  to: string;
  hint: string;
  disabled: boolean;
  onAnswer: (text: string) => void;
}) {
  const [text, setText] = useAnswerDraft(props.to);
  return (
    <form
      className="flex gap-1"
      onSubmit={(event) => {
        event.preventDefault();
        props.onAnswer(text);
      }}
    >
      <Input
        aria-label={props.hint}
        placeholder={props.hint}
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
      <Button type="submit" size="sm" disabled={props.disabled || !text.trim()}>
        <Send aria-hidden /> Send
      </Button>
    </form>
  );
}
