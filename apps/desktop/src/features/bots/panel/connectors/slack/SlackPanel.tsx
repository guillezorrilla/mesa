import { timeAgo } from '@mesa/core/browser';
import { ChevronDown } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { PickMenu } from '@/components/PickMenu';
import { Button } from '@/components/ui/button';
import type { useChange } from '@/lib/useChange';
import { useCommand } from '@/lib/useCommand';
import { BotAvatar } from '../../../avatar/BotAvatar';
import { botLabel } from '../../../botName';
import { useBotsContext } from '../../../useBots';
import { AskLine } from '../HowToAsk';
import { PeopleField } from '../PeopleField';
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
  const now = Date.now();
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
          <p className="text-state-waiting text-xs">{deaf.why}</p>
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
      <DefaultBot
        of={slack.defaultBot}
        disabled={acting}
        onPick={(name) => change('slack.default', { bot: name })}
      />
      <div className="space-y-1.5">
        <Muted size="xs">Who can ask. Asks run on this Mac with your access.</Muted>
        <PeopleField
          label="Who can ask in Slack"
          people={people.map(({ id, name }) => ({ key: id, name: name ?? id, id: name && id }))}
          disabled={acting}
          add="Add a member id"
          field={{ label: 'Their Slack member id', placeholder: 'U...' }}
          onAdd={(typed) => set(typed.trim(), true)}
          onRemove={(member) => set(member, false)}
        />
        {!slack.asks && <Muted size="xs">Asks are off: only you can ask.</Muted>}
      </div>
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

/** The bot asked when a mention names none, with its picker. */
function DefaultBot(props: {
  of: string | undefined;
  disabled: boolean;
  onPick: (name: string) => unknown;
}) {
  const bots = useBotsContext()?.bots ?? [];
  const picked = bots.find(({ name }) => name === props.of);
  return (
    <div className="flex items-center justify-between gap-3">
      <Muted size="xs">When no bot is named</Muted>
      <PickMenu
        label="The bot asked when none is named"
        search="Find a bot"
        empty="No bot by that name"
        items={bots.map(({ name }) => ({ value: name, name: botLabel(name) }))}
        picked={props.of ? [props.of] : []}
        onPick={props.onPick}
        trigger={
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={props.disabled}
            aria-label={`When no bot is named: ${props.of ? botLabel(props.of) : 'nobody'}`}
          >
            {picked && <BotAvatar avatar={picked.avatar} size={16} />}
            {props.of ? botLabel(props.of) : 'Pick a bot'}
            <ChevronDown aria-hidden className="text-muted-foreground" />
          </Button>
        }
      />
    </div>
  );
}
