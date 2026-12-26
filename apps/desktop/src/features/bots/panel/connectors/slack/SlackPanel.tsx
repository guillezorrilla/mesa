import { timeAgo } from '@mesa/core/browser';
import { useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { useChange } from '@/lib/calls/useChange';
import { useCommand } from '@/lib/calls/useCommand';
import { PlaceText } from '@/lib/place/PlaceText';
import { useNow } from '@/lib/time/useNow';
import { AskLine } from '../AskLine';
import { PeopleField } from '../PeopleField';
import { DefaultBotField } from './DefaultBotField';
import { DisconnectSlackDialog } from './DisconnectSlackDialog';
import { SlackAsks } from './SlackAsks';
import { type ConnectedSlack, deafWords, gapWords } from './slackWords';

type Change = ReturnType<typeof useChange>['change'];

/** What the Slack row unfolds to: where it is connected, how to ask, who may, and the last asks. */
export function SlackPanel(props: {
  slack: ConnectedSlack;
  bot: string;
  change: Change;
  acting: boolean;
}) {
  const { slack, bot, change, acting } = props;
  const askers = useCommand('slack.askers');
  const [leaving, setLeaving] = useState(false);
  const works = slack.status === 'connected';
  const deaf = works ? deafWords(slack) : undefined;
  const app = slack.bot.name ?? 'the app';
  const now = useNow();
  const people =
    askers.data?.askers ?? slack.askers.map((id): { id: string; name?: string } => ({ id }));
  const set = async (member: string, add: boolean) => {
    const done = await change(add ? 'slack.askers.add' : 'slack.askers.remove', { member });
    await askers.refresh();
    return !!done;
  };
  return (
    <>
      <div className="space-y-0.5">
        <Muted size="xs">
          {slack.team.name} workspace{slack.bot.name && `, as @${slack.bot.name}`}, for every bot.{' '}
          {slack.lastEvent ? `Last mention ${timeAgo(slack.lastEvent, now)}.` : 'No mention yet.'}
        </Muted>
        {slack.lastGap && (
          <Muted size="xs">
            Last gap in listening: {gapWords(slack.lastGap, now)}.
            {slack.lastGap.missed && ' Mentions sent then may not have arrived: ask again.'}
          </Muted>
        )}
      </div>
      {!works && (
        <p className="text-state-waiting text-xs">
          Slack no longer takes the app's tokens ({slack.error}), so nobody can ask.
        </p>
      )}
      {deaf && (
        <div className="flex items-center justify-between gap-3">
          <p className="text-state-waiting text-xs">
            <PlaceText>{deaf.why}</PlaceText>
          </p>
          {deaf.start && (
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={acting}
              onClick={() => void change('slack.listen')}
            >
              {deaf.start}
            </Button>
          )}
        </div>
      )}
      <ul aria-label="How to ask in Slack">
        <AskLine words={`@${app} ${bot}`} after=" then your question, in a channel it is in" />
      </ul>
      <DefaultBotField
        of={slack.defaultBot}
        disabled={acting}
        onPick={(name) => change('slack.default', { bot: name })}
      />
      <PeopleField
        label="Who can ask in Slack"
        people={people.map(({ id, name }) => ({ key: id, name: name ?? id, id: name && id }))}
        disabled={acting}
        add="Add a member id"
        field={{ label: 'Their Slack member id', placeholder: 'U...' }}
        onAdd={(typed) => set(typed.trim(), true)}
        onRemove={(member) => set(member, false)}
      >
        {!slack.asks && <Muted size="xs">Asks are off: only you can ask.</Muted>}
      </PeopleField>
      <SlackAsks bot={bot} />
      <div className="flex justify-end">
        <Button
          type="button"
          size="xs"
          variant="ghost"
          className="text-muted-foreground"
          onClick={() => setLeaving(true)}
        >
          Disconnect Slack
        </Button>
      </div>
      {leaving && (
        <DisconnectSlackDialog
          team={slack.team.name}
          acting={acting}
          onConfirm={() => void change('slack.disconnect').then(() => setLeaving(false))}
          onCancel={() => setLeaving(false)}
        />
      )}
    </>
  );
}
