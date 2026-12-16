import { useEffect } from 'react';
import { AgoTime } from '@/components/AgoTime';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { useCommand } from '@/lib/useCommand';
import { botLabel } from '../../../botName';
import { askState, failedWords } from './slackWords';

const SHOWN = 10;
const EVERY_MS = 10_000;

/** The last asks from Slack, of every bot: who, where, what came of it and when, never the words. */
export function SlackAsks({ bot }: { bot: string }) {
  const { data, refresh } = useCommand('slack.asks');
  useEffect(() => {
    const timer = window.setInterval(() => void refresh(), EVERY_MS);
    return () => window.clearInterval(timer);
  }, [refresh]);
  if (!data) return null;
  return (
    <div className="space-y-1.5 border-t pt-3">
      <Muted size="xs">Recent asks</Muted>
      {!data.length && <Muted size="xs">Nobody asked from Slack yet.</Muted>}
      <ul aria-label="Recent asks from Slack" className="space-y-1 text-xs">
        {data.slice(0, SHOWN).map((ask) => {
          const [words, tone] = askState(ask);
          const why = failedWords(ask);
          return (
            <li key={ask.id}>
              <div className="flex items-baseline gap-2">
                <span className="min-w-0 flex-1 truncate">
                  {ask.user.name ?? ask.user.id}
                  {ask.user.name && (
                    <span className="ml-1.5 text-muted-foreground">{ask.user.id}</span>
                  )}
                </span>
                <ExternalLink
                  href={ask.channel.url}
                  className="shrink-0 text-muted-foreground underline-offset-2 hover:text-foreground hover:underline"
                >
                  <span className="sr-only">Open channel </span>
                  {ask.channel.id}
                </ExternalLink>
                <span className={`shrink-0 ${tone}`}>
                  {ask.bot && ask.bot !== bot && `${botLabel(ask.bot)}: `}
                  {words}
                </span>
                <span className="w-8 shrink-0 text-right">
                  <AgoTime at={ask.at} />
                </span>
              </div>
              {why && <Muted size="xs">{why}.</Muted>}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
