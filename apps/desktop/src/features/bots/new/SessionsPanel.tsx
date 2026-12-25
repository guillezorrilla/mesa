import type { BotSuggestion, BotSuggestions } from '@mesa/core';
import { counted, money } from '@mesa/core/browser';
import { ChevronRight, Clock, History, Loader2, Zap } from 'lucide-react';
import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { DEFAULT_AVATAR } from '../avatar/avatarId';
import { BotAvatar } from '../avatar/BotAvatar';
import { longDay } from '../when';
import type { NewBot } from './useNewBot';

/**
 * From my sessions: what a look at them reads and costs, started only here, then the bots it found
 * as a list, each opening as a bot to change and create.
 */
export function SessionsPanel({ bot }: { bot: NewBot }) {
  const { look, suggestions } = bot;
  if (!look.data)
    return (
      <Centered>
        <Muted>{look.error ? look.error.message : 'Counting your sessions...'}</Muted>
      </Centered>
    );
  const { sessions, days, enough, message } = look.data;
  if (suggestions.length > 0)
    return (
      <div className="space-y-4" data-testid="found-bots">
        <header className="space-y-1">
          <h3 className="font-semibold text-lg">
            {counted(suggestions.length, 'bot')} for the work you repeat
          </h3>
          <Muted>Open one to see what it does. Nothing is made until you create it.</Muted>
        </header>
        <ul aria-label="Suggested bots" className="divide-y overflow-hidden rounded-lg border">
          {suggestions.map((suggestion) => (
            <FoundBot
              key={suggestion.id}
              suggestion={suggestion}
              onOpen={() => bot.choose({ kind: 'suggestion', id: suggestion.id })}
            />
          ))}
        </ul>
        {enough && (
          <div className="flex items-center gap-3">
            <LookButton bot={bot} again />
            <Cost data={look.data} />
          </div>
        )}
      </div>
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
          <LookButton bot={bot} />
          <Cost data={look.data} />
        </>
      ) : (
        <Muted className="max-w-96 text-balance" data-testid="thin-history">
          {message}. Start from a template instead.
        </Muted>
      )}
    </Centered>
  );
}

/** A bot it found: what it is for, when it would work, and the sessions that ask for it. */
function FoundBot(props: { suggestion: BotSuggestion; onOpen: () => void }) {
  const { template, sessions, since, project } = props.suggestion;
  const rule = template.rules.find(({ checkIn }) => !checkIn);
  return (
    <li>
      <button
        type="button"
        data-testid="found-bot"
        onClick={props.onOpen}
        className="group flex w-full items-center gap-4 px-4 py-3.5 text-left outline-none hover:bg-accent/60 focus-visible:bg-accent/60 focus-visible:ring-[3px] focus-visible:ring-ring/80 focus-visible:ring-inset"
      >
        <BotAvatar avatar={template.avatar ?? DEFAULT_AVATAR} size={48} />
        <span className="min-w-0 flex-1 space-y-1">
          <span className="flex items-baseline gap-2">
            <span className="truncate font-semibold text-sm">{template.name}</span>
            {project && <span className="text-muted-foreground text-xs">{project}</span>}
          </span>
          <span className="line-clamp-2 text-sm">{template.pitch}</span>
          <span className="flex flex-wrap gap-x-4 gap-y-1 text-muted-foreground text-xs [&_svg]:size-3.5">
            <span className="flex items-center gap-1.5">
              <History aria-hidden />
              {counted(sessions.length, 'session')} since {longDay(since)}
            </span>
            {rule && (
              <span className="flex items-center gap-1.5">
                {rule.when === 'cron' ? <Clock aria-hidden /> : <Zap aria-hidden />}
                {rule.says}
              </span>
            )}
          </span>
        </span>
        <ChevronRight
          aria-hidden
          className="size-4 shrink-0 text-muted-foreground group-hover:text-foreground"
        />
      </button>
    </li>
  );
}

/** Starts the look, and says it runs: another start can be chosen meanwhile. */
function LookButton({ bot: { look }, again }: { bot: NewBot; again?: boolean }) {
  return (
    <Button
      type="button"
      data-testid="look-at-sessions"
      {...(again && { variant: 'outline', size: 'sm' })}
      disabled={look.looking}
      onClick={() => void look.start()}
    >
      {look.looking && <Loader2 aria-hidden className="animate-spin motion-reduce:animate-none" />}
      {look.looking ? 'Reading the goals...' : again ? 'Look again' : 'Look at my sessions'}
    </Button>
  );
}

const Cost = ({ data: { estimatedCostUsd } }: { data: BotSuggestions }) => (
  <Muted size="xs">
    {estimatedCostUsd === null
      ? 'Its cost is not known for your default agent'
      : `Costs about ${money(estimatedCostUsd)}`}
  </Muted>
);

const Centered = (props: { children: ReactNode }) => (
  <div className="flex min-h-full flex-col items-center justify-center gap-4 text-center">
    {props.children}
  </div>
);
