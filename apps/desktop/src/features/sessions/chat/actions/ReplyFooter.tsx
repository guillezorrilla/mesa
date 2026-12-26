import type { ChatMessage } from '@mesa/core';
import { use } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { useNow } from '@/lib/time/useNow';
import { MessageContext } from './useMessageActions';

function Continue({ at }: { at: string }) {
  const actions = use(MessageContext);
  const ready = useNow() >= Date.parse(at);
  if (!actions?.live || !Number.isFinite(Date.parse(at))) return null;
  return ready ? (
    <Button
      size="sm"
      variant="outline"
      onClick={() => actions.compose.current?.(undefined, 'continue')}
    >
      Continue
    </Button>
  ) : (
    <span>Resets {new Date(at).toLocaleString()}</span>
  );
}

export function ReplyFooter({ message }: { message: ChatMessage }) {
  const footer = message.footer;
  if (!footer) return null;
  const { model, elapsedMs, usage, error, resetsAt } = footer;
  const parts = [model, elapsedMs != null && `${Math.round(elapsedMs / 100) / 10}s`];
  if (usage)
    for (const [name, value] of Object.entries(usage)) {
      const label = name.replace('Tokens', '').replace(/[A-Z]/g, (s) => ` ${s.toLowerCase()}`);
      parts.push(`${value.toLocaleString()} ${label}`);
    }
  return (
    <div className="mt-1 flex flex-wrap items-center gap-2 text-muted-foreground text-xs tabular-nums">
      <span data-turn-stats>{parts.filter(Boolean).join(' · ')}</span>
      {error && error !== message.text && <ErrorLine>{error}</ErrorLine>}
      {footer.repeated && <span>Repeated {footer.repeated} times</span>}
      {error && resetsAt && <Continue at={resetsAt} />}
    </div>
  );
}
