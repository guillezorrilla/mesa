import type { LookSuggestion } from '@mesa/core';
import { GitPullRequest, ListChecks, MessageSquare, Ticket } from 'lucide-react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { useToast } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Button, buttonVariants } from '@/components/ui/button';
import { useChange } from '@/lib/calls/useChange';
import { useOpenItem } from '../../activity/openItem';
import { useBotsContext } from '../../useBots';
import type { Suggest } from '../DashboardTab';
import { NeedCard, NeedTitle } from './needs/NeedCard';

const MARKS = {
  'pull-request': GitPullRequest,
  ticket: Ticket,
  session: MessageSquare,
  item: ListChecks,
};

/**
 * The next steps the bot suggests. Start puts what to ask in the message box, unsent; Dismiss keeps
 * the same one away.
 */
export function SuggestionRows(props: {
  name: string;
  suggestions: readonly LookSuggestion[];
  /** None beside a session that is not the bot's Home. */
  suggest?: Suggest;
  onChanged: () => Promise<unknown>;
}) {
  const { name, suggest } = props;
  const toast = useToast();
  const { change, acting } = useChange(props.onChanged);
  const start = ({ id, ask }: LookSuggestion) => {
    if (suggest?.(ask)) void change('bots.lookStart', { name, id });
    else toast('Your message has a draft: send or clear it first');
  };
  return (
    <div className="space-y-1">
      {props.suggestions.map((each) => {
        const Mark = MARKS[each.source];
        return (
          <NeedCard
            key={each.id}
            label={`Suggestion: ${each.title}`}
            mark={<Mark aria-hidden />}
            title={<NeedTitle>{each.title}</NeedTitle>}
            at={each.at}
          >
            <p className="text-muted-foreground text-xs">{each.why}</p>
            <div className="flex flex-wrap gap-1.5">
              {suggest && (
                <Button size="xs" disabled={acting} onClick={() => start(each)}>
                  Start
                </Button>
              )}
              <Open of={each} />
              <Button
                size="xs"
                variant="ghost"
                disabled={acting}
                onClick={() => void change('bots.lookDismiss', { name, id: each.id })}
              >
                Dismiss
              </Button>
            </div>
          </NeedCard>
        );
      })}
      {!suggest && <Muted size="xs">Open its Home chat to start one.</Muted>}
    </div>
  );
}

/** Opens what the suggestion is about: its page, its session or the bot's item. */
function Open({ of: { url, session, item } }: { of: LookSuggestion }) {
  const bots = useBotsContext();
  const openItem = useOpenItem();
  if (url)
    return (
      <ExternalLink href={url} className={buttonVariants({ size: 'xs', variant: 'outline' })}>
        Open
      </ExternalLink>
    );
  const open = session
    ? () => bots?.openView({ kind: 'session', id: session })
    : item && openItem && (() => openItem(item));
  return (
    open && (
      <Button size="xs" variant="outline" onClick={open}>
        Open
      </Button>
    )
  );
}
