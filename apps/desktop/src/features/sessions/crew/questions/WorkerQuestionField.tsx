import { useRun } from '@/lib/calls/useCommand';
import { AnswerField } from '../../answer/AnswerField';
import { forgetAnswer } from '../../answer/answerDraft';

/**
 * The reply box to one open question a worker asked its parent (`mesa report question`): Send
 * answers it through `mesa reports reply`, then `onAnswered` drops it from the caller's list.
 */
export function WorkerQuestionField(props: {
  question: string;
  /** The reply box's accessible name. */
  label: string;
  placeholder?: string;
  replyingTo?: string;
  onAnswered: () => void;
}) {
  const run = useRun();
  return (
    <AnswerField
      to={props.question}
      label={props.label}
      placeholder={props.placeholder}
      replyingTo={props.replyingTo}
      onAnswer={async (answer) => {
        if (!(await run('reports.reply', { question: props.question, answer }))) return;
        forgetAnswer(props.question);
        props.onAnswered();
      }}
    />
  );
}
