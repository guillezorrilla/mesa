import type { PhonePrompt } from '@mesa/core/phone';
import { type ReactNode, use } from 'react';
import { PermissionPrompt } from './PermissionPrompt';
import { QuestionPrompt } from './QuestionPrompt';
import { UnsupportedPromptCard } from './UnsupportedPromptCard';
import type { Choice } from './useAnswer';

/** The prompt as its kind shows it, or the reply bar under why the phone cannot answer it. */
export function PromptBody({
  read,
  title,
  busy,
  onAnswer,
  children,
}: {
  read: Promise<PhonePrompt | undefined>;
  title: string;
  /** The answer on its way, in words. */
  busy?: string;
  onAnswer: (choice: Choice) => void;
  children: ReactNode;
}) {
  const prompt = use(read);
  if (!prompt) return children;
  if (prompt.status === 'unsupported')
    return (
      <>
        <UnsupportedPromptCard />
        {children}
      </>
    );
  const Shown = prompt.kind === 'question' ? QuestionPrompt : PermissionPrompt;
  return <Shown prompt={prompt} title={title} busy={busy} onAnswer={onAnswer} />;
}
