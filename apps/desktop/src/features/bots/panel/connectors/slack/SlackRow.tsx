import type { SlackStatus } from '@mesa/core';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Switch } from '@/components/ui/switch';
import { useChange } from '@/lib/calls/useChange';
import { ConnectorRow, UnconnectedRow } from '../ConnectorRow';
import { Connected, Warned } from '../ConnectorStatus';
import { peopleWords } from '../placeWords';
import { SlackPanel } from './SlackPanel';
import { SlackSetupDialog } from './SlackSetupDialog';

/** Slack, one connection for every bot: Connect, or its switch over how to ask, who may and what was asked. */
export function SlackRow(props: {
  slack: SlackStatus;
  /** The bot whose panel shows it. */
  bot: string;
  onChanged: () => Promise<unknown>;
}) {
  const { slack, onChanged } = props;
  const { change, acting } = useChange(onChanged);
  const [setup, setSetup] = useState(false);
  const button = (
    <Button type="button" size="sm" variant="outline" onClick={() => setSetup(true)}>
      {slack.connected ? 'Reconnect' : 'Connect'}
    </Button>
  );
  const broken = slack.status === 'needs-reconnect';
  return (
    <>
      {slack.connected ? (
        <ConnectorRow
          icon="slack"
          name="Slack"
          status={
            broken ? (
              <Warned>Needs a reconnect</Warned>
            ) : slack.listening ? (
              <Connected />
            ) : (
              <Warned>Not listening</Warned>
            )
          }
          aside={broken ? undefined : peopleWords({ askers: slack.asks ? slack.askers : [] })}
          control={
            broken ? (
              button
            ) : (
              <Switch
                aria-label="Asks from other people in Slack"
                checked={slack.asks}
                disabled={acting}
                onCheckedChange={(on) => void change('slack.switch', { on })}
              />
            )
          }
        >
          <SlackPanel slack={slack} bot={props.bot} change={change} acting={acting} />
        </ConnectorRow>
      ) : (
        <UnconnectedRow icon="slack" name="Slack" status="Not connected">
          {button}
        </UnconnectedRow>
      )}
      {setup && (
        <SlackSetupDialog slack={slack} onConnected={onChanged} onClose={() => setSetup(false)} />
      )}
    </>
  );
}
