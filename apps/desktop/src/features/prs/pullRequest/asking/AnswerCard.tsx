import { Bot } from 'lucide-react';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Button } from '@/components/ui/button';
import { shortPlace } from '../threads/threadPlace';
import { agentWord } from './agentWord';
import type { Answer } from './usePrAsks';

/** The agent's answer on the lines I asked about. */
export function AnswerCard(props: {
  answer: Answer;
  /** Where it is, when nothing around it says so. */
  placed?: boolean;
  /** Opens it as a comment of mine on the same lines. */
  onUse: () => void;
  onClose: () => void;
}) {
  const { place, question, answer, agent } = props.answer;
  return (
    <article
      aria-label={`Answer, ${shortPlace(place)}`}
      className="my-1.5 max-w-3xl rounded-md border bg-background px-3 py-2.5 font-sans"
    >
      <div className="flex flex-wrap items-center gap-x-2">
        <Bot aria-hidden className="size-4 shrink-0 text-primary" />
        {props.placed && (
          <span className="min-w-0 truncate font-mono text-muted-foreground text-xs">
            {shortPlace(place)}
          </span>
        )}
        <span className="font-medium text-[13px]">{agentWord(agent)} answered</span>
        <span className="ml-auto text-muted-foreground text-xs">Only you see this</span>
      </div>
      <p className="mt-1 whitespace-pre-wrap break-words text-[13px] text-muted-foreground">
        {question}
      </p>
      <div className="mt-1 break-words text-sm leading-relaxed">
        <MarkdownView text={answer} />
      </div>
      {place.outdated && (
        <p className="mt-1 text-muted-foreground text-xs">The branch changed since you asked.</p>
      )}
      <div className="mt-2 flex flex-wrap items-center gap-1.5">
        <Button size="xs" variant="outline" onClick={props.onUse}>
          Use as my comment
        </Button>
        <Button size="xs" variant="ghost" className="text-muted-foreground" onClick={props.onClose}>
          Close
        </Button>
      </div>
    </article>
  );
}
