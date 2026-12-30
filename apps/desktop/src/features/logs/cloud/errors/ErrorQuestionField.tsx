import type { CloudErrorGroup } from '@mesa/core';
import { agentLabel, entryQuery, serviceRefOf } from '@mesa/core/browser';
import { SquareArrowOutUpRight } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import type { CloudAsked, CloudFilters } from '@/lib/client/projects/logs';
import { AskAnswerPanel } from '../ask/AskAnswerPanel';
import { AskDialogs } from '../ask/AskDialogs';
import { AskPendingPanel } from '../ask/AskPendingPanel';
import { useLogAsk } from '../ask/useLogAsk';
import { LogAskButton } from '../LogAskButton';

/** Follow-ups stay with the group. The full conversation is also in the Query library. */
export function ErrorQuestionField(props: {
  group: CloudErrorGroup;
  filters: CloudFilters;
  onAsked: () => void;
  onCarry: (conversation: string) => void;
  onExplore: (query: CloudFilters) => void;
}) {
  const { group, filters } = props;
  const [answer, setAnswer] = useState<CloudAsked>();
  const [question, setQuestion] = useState('');
  const shown = group.services.map((service) => serviceRefOf({ project: group.project, service }));
  const ask = useLogAsk(
    filters,
    answer?.conversation,
    (result) => {
      setAnswer(result);
      setQuestion('');
      props.onAsked();
    },
    shown,
  );
  return (
    <section className="grid min-w-0 gap-2" aria-label="Ask about this error">
      <form
        className="flex min-w-0 gap-2"
        // No action: one holds back the answer as it streams in.
        onSubmit={(event) => {
          event.preventDefault();
          if (!ask.busy && question.trim())
            void ask.ask(question.trim(), { group: `${group.project}/${group.id}` });
        }}
      >
        <Input
          aria-label="Question about this error"
          placeholder={
            answer
              ? `Ask ${ask.name} a follow-up`
              : `Ask ${ask.name} about this error, e.g. Who was affected?`
          }
          value={question}
          disabled={ask.busy}
          onChange={(event) => setQuestion(event.currentTarget.value)}
        />
        <LogAskButton size="default" variant="outline" busy={ask.busy} empty={!question.trim()} />
      </form>
      {ask.asking ? (
        <ol>
          <AskPendingPanel {...ask.asking} />
        </ol>
      ) : (
        answer && (
          <div role="status" className="grid gap-2 rounded-md bg-panel p-3">
            {answer.run.agent && (
              <span className="text-xs font-semibold">{agentLabel(answer.run.agent)}</span>
            )}
            <AskAnswerPanel
              answer={answer.answer}
              cited={answer.cited}
              onCite={(id) => props.onExplore({ ...filters, filter: entryQuery(id) })}
              onApply={(filter) => props.onExplore({ ...filters, filter })}
            />
            <Button
              size="sm"
              variant="outline"
              className="justify-self-start"
              onClick={() => props.onCarry(answer.conversation)}
            >
              <SquareArrowOutUpRight aria-hidden />
              Open in a session
            </Button>
          </div>
        )
      )}
      <AskDialogs ask={ask} />
    </section>
  );
}
