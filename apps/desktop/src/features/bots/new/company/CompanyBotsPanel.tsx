import type { CompanyBot } from '@mesa/core';
import { BookOpen, Zap } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { BotAvatar } from '../../avatar/BotAvatar';
import { botLabel } from '../../botName';
import type { NewBot } from '../useNewBot';

/** From the company: the bots its people share, the suggested ones first, each opening whole. */
export function CompanyBotsPanel({ bot }: { bot: NewBot }) {
  return (
    <div className="space-y-4" data-testid="company-bots">
      <header className="space-y-1">
        <h3 className="font-semibold text-lg">Bots your colleagues made</h3>
        <Muted>
          Pick one to see all of it. Nothing runs until you switch it on, and it runs on your plan.
        </Muted>
      </header>
      <ul aria-label={`Bots of ${bot.company.company}`} className="space-y-2.5">
        {bot.company.bots.map((each) => (
          <Row
            key={each.name}
            bot={each}
            onOpen={() => bot.choose({ kind: 'company-bot', id: each.name })}
          />
        ))}
      </ul>
    </div>
  );
}

function Row({ bot, onOpen }: { bot: CompanyBot; onOpen: () => void }) {
  const wakes = (bot.wakes ?? []).map(({ when }) => when).join('; ');
  return (
    <li
      data-testid="company-bot"
      className="flex items-center gap-4 rounded-lg border px-4 py-3 text-sm"
    >
      <BotAvatar avatar={bot.avatar} size={48} />
      <div className="min-w-0 flex-1 space-y-1">
        <p className="flex items-center gap-2">
          <span className="truncate font-semibold">{botLabel(bot.name)}</span>
          {bot.suggested && (
            <span className="shrink-0 rounded bg-state-working/10 px-1.5 py-0.5 text-state-working text-xs">
              Suggested
            </span>
          )}
          {bot.installed.length > 0 && (
            <span className="truncate text-muted-foreground text-xs">
              Here as {bot.installed.map(botLabel).join(', ')}
            </span>
          )}
        </p>
        {bot.problem ? (
          <p className="break-words text-state-waiting text-xs">{bot.problem}</p>
        ) : (
          <>
            <p className="line-clamp-2">{bot.purpose}</p>
            <div className="flex flex-wrap gap-x-4 gap-y-1 text-muted-foreground text-xs [&_svg]:size-3.5 [&_svg]:shrink-0">
              <span className="flex items-center gap-1.5">
                <Zap aria-hidden /> {wakes || 'Works when you ask it'}
              </span>
              {!!bot.skills?.length && (
                <span className="flex items-center gap-1.5">
                  <BookOpen aria-hidden /> Needs {bot.skills.join(', ')}
                </span>
              )}
            </div>
          </>
        )}
      </div>
      {!bot.problem && (
        <Button
          type="button"
          variant="outline"
          size="sm"
          aria-label={`Look at ${botLabel(bot.name)}`}
          onClick={onOpen}
        >
          Look at it
        </Button>
      )}
    </li>
  );
}
