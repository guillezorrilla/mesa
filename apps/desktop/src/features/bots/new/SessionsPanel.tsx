import { counted, money } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { Muted } from '@/components/Muted';
import { StartProgress } from '@/components/StartProgress';
import { Button } from '@/components/ui/button';
import { BotAvatar } from '../avatar/BotAvatar';
import type { NewBot } from './useNewBot';

/**
 * From my sessions: what a look at them reads and costs, started only here. What it finds joins the
 * list, the first one chosen.
 */
export function SessionsPanel({ bot }: { bot: NewBot }) {
  const { look } = bot;
  if (!look.data)
    return (
      <Centered>
        <Muted>{look.error ? look.error.message : 'Counting your sessions...'}</Muted>
      </Centered>
    );
  const { sessions, days, enough, message, estimatedCostUsd } = look.data;
  if (look.steps)
    return (
      <StartProgress
        title="Looking for work you repeat"
        steps={look.steps}
        onBack={look.back}
        onSession={() => {}}
      />
    );
  return (
    <Centered>
      <div className="flex gap-2" aria-hidden>
        {['owl-green', 'cat-blue', 'fox-purple'].map((avatar) => (
          <BotAvatar key={avatar} avatar={avatar} size={48} />
        ))}
      </div>
      <h3 className="font-semibold text-lg">Find bots in the work you repeat</h3>
      {enough ? (
        <>
          <Muted className="max-w-96 text-balance">
            Mesa reads the goals of your last {counted(sessions, 'session')}, from {days} days, and
            suggests up to five bots. It does not read the chats.
          </Muted>
          {look.nothing && <p role="status">No work in them repeats enough for a bot.</p>}
          <Button type="button" data-testid="look-at-sessions" onClick={() => void look.start()}>
            Look at my sessions
          </Button>
          <Muted size="xs">
            {estimatedCostUsd === null
              ? 'Its cost is not known for your default agent'
              : `Costs about ${money(estimatedCostUsd)}`}
          </Muted>
        </>
      ) : (
        <Muted className="max-w-96 text-balance" data-testid="thin-history">
          {message}. Start from a template instead.
        </Muted>
      )}
    </Centered>
  );
}

const Centered = (props: { children: ReactNode }) => (
  <div className="flex min-h-full flex-col items-center justify-center gap-4 text-center">
    {props.children}
  </div>
);
