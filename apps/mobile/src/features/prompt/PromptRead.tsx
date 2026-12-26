import { type ReactNode, Suspense } from 'react';
import { PromptBody } from './PromptBody';
import type { Choice } from './useAnswer';
import { usePromptRead } from './usePromptRead';

/** One pending prompt, read from the Mac when shown; keyed by the prompt, so a new one reads anew. */
export function PromptRead(props: {
  id: string;
  title: string;
  busy?: string;
  onAnswer: (choice: Choice) => void;
  /** The reply bar, for while the prompt is read and for one the phone cannot answer. */
  children: ReactNode;
}) {
  const read = usePromptRead(props.id);
  return (
    <Suspense fallback={props.children}>
      <PromptBody read={read} {...props} />
    </Suspense>
  );
}
