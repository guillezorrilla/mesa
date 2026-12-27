import type { PhonePrompt, QuestionAnswer } from '@mesa/core/phone';
import { View } from 'react-native';
import { BusyLine } from '@/components/BusyLine';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Text } from '@/components/ui/text';
import { DockCard } from './DockCard';
import { OptionRow } from './OptionRow';
import type { Choice } from './useAnswer';
import { useQuestionSteps } from './useQuestionSteps';

/**
 * What the agent asks, one question at a time with its place among them, and one send at the end.
 * A plain question is one step of the same card, answered as an older Mac takes it.
 */
export function QuestionPrompt({
  prompt,
  title,
  busy,
  onAnswer,
}: {
  prompt: Extract<PhonePrompt, { status: 'pending' }>;
  title: string;
  busy?: string;
  onAnswer: (choice: Choice) => void;
}) {
  const { questions } = prompt;
  const asked = questions ?? [{ question: prompt.summary, multi: false, options: prompt.options }];
  const count = asked.length;
  const send = (answers: QuestionAnswer[]) => {
    const words = count > 1 ? `${count} answers` : 'your answer';
    onAnswer({ prompt: prompt.id, label: words, ...(questions ? { answers } : answers[0]) });
  };
  const { at, question, draft, last, ready, pick, type, back, next } = useQuestionSteps(
    asked,
    send,
  );
  if (!question) return null;
  return (
    <DockCard
      says={`${title} asks`}
      count={count > 1 ? `${at + 1} of ${count}` : undefined}
      foot={
        busy ? (
          <BusyLine label={busy} />
        ) : (
          <View className="flex-row gap-2">
            {at > 0 ? (
              <Button variant="secondary" onPress={back}>
                <Text>Back</Text>
              </Button>
            ) : null}
            <Button className="flex-1" disabled={!ready} onPress={next}>
              <Text>{last ? (count > 1 ? `Send ${count} answers` : 'Send answer') : 'Next'}</Text>
            </Button>
          </View>
        )
      }
    >
      <View className="gap-1" accessibilityLiveRegion="polite">
        <Text selectable role="heading" className="font-semibold text-[17px] leading-6">
          {question.question}
        </Text>
        {question.multi ? <Text variant="muted">Pick any that fit</Text> : null}
      </View>
      <View role={question.multi ? 'group' : 'radiogroup'} className="gap-2">
        {question.options.map((option) => (
          <OptionRow
            key={`${at}-${option.id}`}
            option={option}
            multi={question.multi}
            picked={draft.options.includes(option.id)}
            disabled={Boolean(busy)}
            onPress={() => pick(option.id)}
          />
        ))}
        {questions || prompt.freeText ? (
          <Input
            value={draft.text}
            onChangeText={type}
            editable={!busy}
            placeholder="Or type your own answer"
            accessibilityLabel="Or type your own answer"
          />
        ) : null}
      </View>
    </DockCard>
  );
}
