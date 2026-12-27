import type { ChatMessage } from '@mesa/core';
import { use } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { useNow } from '@/lib/time/useNow';
import { useRowChoice } from '../reading/reading';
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
  const [expanded, setExpanded] = useRowChoice(`usage:${message.id}`, false);
  const footer = message.footer;
  if (!footer) return null;
  const { model, elapsedMs, usage, error, resetsAt } = footer;
  const tokens = Object.entries(usage ?? {}).map(([name, value]) => {
    const label = name.replace('Tokens', '').replace(/[A-Z]/g, (s) => ` ${s.toLowerCase()}`);
    return `${value.toLocaleString()} ${label}`;
  });
  return (
    <div className="mt-1 flex flex-wrap items-center gap-2 text-muted-foreground text-xs tabular-nums">
      <div data-turn-stats className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        {model && <span className="font-medium">{model}</span>}
        {elapsedMs != null && <span>{Math.round(elapsedMs / 100) / 10}s</span>}
        {tokens.length > 0 && (
          <details open={expanded} onToggle={(event) => setExpanded(event.currentTarget.open)}>
            <summary className="cursor-pointer rounded-sm hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
              {usage?.outputTokens != null
                ? `${usage.outputTokens.toLocaleString()} output tokens`
                : 'Token usage'}
            </summary>
            <ul className="mt-1 flex flex-wrap gap-x-3 gap-y-1">
              {tokens.map((token) => (
                <li key={token}>{token}</li>
              ))}
            </ul>
          </details>
        )}
      </div>
      {error && error !== message.text && <ErrorLine>{error}</ErrorLine>}
      {footer.repeated && <span>Repeated {footer.repeated} times</span>}
      {error && resetsAt && <Continue at={resetsAt} />}
    </div>
  );
}
