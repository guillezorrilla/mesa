import type { ChatMessage } from '@mesa/core';
import { duration } from '@mesa/core/browser';
import { use } from 'react';
import { ChatReading } from './reading';

export function TurnStats({ footer }: { footer: ChatMessage['footer'] }) {
  const { settings } = use(ChatReading);
  if (!settings.stats || !footer) return null;
  const { model, elapsedMs, usage } = footer;
  const facts = [
    model,
    elapsedMs !== undefined && duration(Math.round(elapsedMs / 1000)),
    usage?.inputTokens !== undefined && `${usage.inputTokens} in`,
    usage?.outputTokens !== undefined && `${usage.outputTokens} out`,
  ].filter(Boolean);
  return facts.length ? (
    <footer data-turn-stats className="mt-1 text-xs text-muted-foreground tabular-nums">
      {facts.join(' · ')}
    </footer>
  ) : null;
}
