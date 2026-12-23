import type { Advice } from '@mesa/core';
import { crewTitle } from '@mesa/core/browser';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { botLabel } from '../botName';
import type { BotSession } from '../useBots';

/** Who asked, as a person knows it: the bot, else the session by its title. */
export function askerOf({ author, project }: Advice, sessions: readonly BotSession[]) {
  if (author.bot) return botLabel(author.bot);
  const row = sessions.find(({ id }) => id === author.session);
  return row ? crewTitle(row) : `A session of ${project}`;
}

/** What an advisor was asked about: the pull request as its link, the question or the plan in full. */
export function AdviceSubject({ entry }: { entry: Advice }) {
  if (entry.kind === 'pull-request')
    return (
      <p className="font-medium">
        <ExternalLink href={entry.url ?? ''} className="hover:underline">
          <span className="font-mono">#{entry.pr}</span> {entry.title}
        </ExternalLink>
      </p>
    );
  return (
    <p className="max-h-60 overflow-y-auto whitespace-pre-wrap break-words font-medium">
      {entry.text ?? 'A go without a plan'}
    </p>
  );
}
