import type { ReactNode } from 'react';
import { View } from 'react-native';
import { AnswerNote } from './AnswerNote';
import { PromptRead } from './PromptRead';
import { noteShown } from './promptText';
import { useAnswer } from './useAnswer';

/**
 * The place under a session's conversation: the prompt it waits on (`title` names the session)
 * instead of the reply bar (`children`), which comes back once it is answered, under how the last
 * answer went. The note outlives the prompt, so a stale answer is still told after the session
 * moved on.
 */
export function PromptDock({
  id,
  title,
  waiting,
  since,
  children,
}: {
  id: string;
  title: string;
  waiting: boolean;
  since: string;
  children: ReactNode;
}) {
  const { last, round, busy, answer } = useAnswer(id, since);
  const answered = last?.outcome.kind === 'answered' && last.at === since;
  return (
    <>
      {last && !busy && noteShown(last, waiting, since) ? (
        <View className="px-4 py-1.5">
          <AnswerNote outcome={last.outcome} />
        </View>
      ) : null}
      {/* Read again for each new prompt, whose hook moves the state's time, and after a stale one. */}
      {waiting && !answered ? (
        <PromptRead key={`${since}:${round}`} id={id} title={title} busy={busy} onAnswer={answer}>
          {children}
        </PromptRead>
      ) : (
        children
      )}
    </>
  );
}
