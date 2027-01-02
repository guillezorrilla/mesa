import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useChange } from '@/lib/calls/useChange';
import { useCommand } from '@/lib/calls/useCommand';
import { botLabel } from '../../../botName';
import { AskersField } from '../../connectors/AskersField';
import { SlackAskersField } from '../../connectors/slack/SlackAskersField';
import type { SettingsWork } from '../settingsWork';

/** Who can ask the bot, in each place that it can be asked in. */
export function AskersPage(props: { work: SettingsWork; onConnectors: () => void }) {
  const { bot, detail, refresh } = props.work;
  const { asks } = detail;
  const slack = useCommand('slack.status');
  const slackChange = useChange(slack.refreshEverywhere);
  const { change, acting } = useChange(refresh);
  // Without a project there is no ticket and no pull request.
  const places = bot.project ? asks.places.filter(({ state }) => state === 'ready') : [];
  const inSlack = slack.data?.connected ? slack.data : undefined;
  return (
    <div className="space-y-5 px-4 pt-1">
      <Muted>
        {botLabel(bot.name)} answers only you until you add others. What they ask runs on this Mac
        with your access.
      </Muted>
      {inSlack && (
        <SlackAskersField slack={inSlack} change={slackChange.change} acting={slackChange.acting} />
      )}
      {places.map((place) => (
        <AskersField
          key={place.place}
          place={place}
          all={asks.askers}
          disabled={acting}
          onChange={async (askers) =>
            !!(await change('bots.set', { name: bot.name, change: [['askers', askers]] }))
          }
        />
      ))}
      {!inSlack && !places.length && (
        <div className="space-y-2">
          <Muted>It can be asked in its chat only: no other place is ready yet.</Muted>
          <Button type="button" size="sm" variant="outline" onClick={props.onConnectors}>
            See where it can be asked
          </Button>
        </div>
      )}
    </div>
  );
}
