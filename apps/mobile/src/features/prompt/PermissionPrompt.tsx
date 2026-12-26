import { type PhonePrompt, promptTitle, typedAnswerHint } from '@mesa/core/phone';
import { useState } from 'react';
import { BusyLine } from '@/components/BusyLine';
import { CodeBlock } from '@/components/CodeBlock';
import { Input } from '@/components/ui/input';
import { Text } from '@/components/ui/text';
import { DockCard } from './DockCard';
import { PromptOptions } from './PromptOptions';
import type { Choice } from './useAnswer';

/**
 * A tool the agent asks to run, as code, with what it may be told; where the Mac takes a reason to
 * deny it, what is typed goes with Deny.
 */
export function PermissionPrompt({
  prompt,
  busy,
  onAnswer,
}: {
  prompt: Extract<PhonePrompt, { status: 'pending' }>;
  busy?: string;
  onAnswer: (choice: Choice) => void;
}) {
  const [reason, setReason] = useState('');
  const choose = ({ id, label }: { id: string; label: string }) =>
    onAnswer({
      prompt: prompt.id,
      label,
      ...(id === 'deny' && reason.trim() ? { text: reason.trim() } : { option: id }),
    });
  return (
    <DockCard
      says="Asks permission"
      foot={
        busy ? (
          <BusyLine label={busy} />
        ) : (
          <PromptOptions options={prompt.options} onChoose={choose} />
        )
      }
    >
      <Text role="heading" className="font-semibold text-[17px]">
        {promptTitle(prompt)}
      </Text>
      <CodeBlock code={prompt.summary} />
      {prompt.freeText ? (
        <Input
          value={reason}
          onChangeText={setReason}
          editable={!busy}
          placeholder={typedAnswerHint(prompt)}
          accessibilityLabel={typedAnswerHint(prompt)}
        />
      ) : null}
    </DockCard>
  );
}
