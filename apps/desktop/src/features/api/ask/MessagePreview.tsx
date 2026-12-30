import type { ApiAsk } from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { useCall } from '@/lib/calls/useCommand';

/** Long enough that typing does not build a message per key. */
const TYPING_MS = 300;

type Message = { ask: ApiAsk; code: { project?: string; checkout?: string } };

/** Every word the agent will read, its standing instructions too, built when it is opened. */
export function MessagePreview(props: Message) {
  return (
    <FoldGroup name="Review context" folded>
      <div className="rounded-lg border bg-panel p-1.5">
        <p className="p-2 text-xs text-muted-foreground">
          Attachments are masked. Your question is sent as written, along with Mesa's standing
          instructions.
        </p>
        <Built {...props} />
      </div>
    </FoldGroup>
  );
}

function Built({ ask, code }: Message) {
  const call = useCall();
  const [built, setBuilt] = useState<{ key: string; prompt?: string | null; error?: string }>();
  const key = ask.question?.trim() ? JSON.stringify({ ...code, ask }) : undefined;
  useEffect(() => {
    if (!key) return;
    let current = true;
    const timer = window.setTimeout(async () => {
      const result = await call('api.investigate', JSON.parse(key));
      if (current)
        setBuilt(
          result.ok ? { key, prompt: result.data.prompt } : { key, error: result.error.message },
        );
    }, TYPING_MS);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [call, key]);
  if (!key) return <p className="text-muted-foreground text-xs">Write a question first.</p>;
  if (built?.key !== key) return <Working>Building the message...</Working>;
  if (built.error) return <ErrorLine>{built.error}</ErrorLine>;
  return <MessageText>{built.prompt}</MessageText>;
}

/** What an agent reads or read, as plain text. */
export function MessageText({ children }: { children?: string | null }) {
  return (
    <pre className="max-h-56 select-text overflow-auto whitespace-pre-wrap rounded-md bg-background p-3 font-mono text-xs [overflow-wrap:anywhere]">
      {children}
    </pre>
  );
}
