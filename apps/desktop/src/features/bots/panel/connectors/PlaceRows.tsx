import type { BotAsks, BotPlace, BotPlaceGap } from '@mesa/core';
import { Muted } from '@/components/Muted';
import { Switch } from '@/components/ui/switch';
import { AskersField } from './AskersField';
import { Connected, ConnectorRow, UnconnectedRow, Warned } from './ConnectorRow';
import { GapAction } from './GapAction';
import { HowToAsk } from './HowToAsk';
import { peopleWords } from './placeWords';

/** A change of the bot's record; false when it was refused, which is toasted. */
export type SetBot = (key: string, value: string) => Promise<boolean>;

/** A place the bot can be asked in, with its switch; it unfolds to how to ask there and who may. */
export function ReadyRow(props: {
  place: BotPlace & { state: 'ready' };
  asks: BotAsks;
  project: string;
  acting: boolean;
  onSet: SetBot;
  onChanged: () => unknown;
}) {
  const { place, asks, acting } = props;
  const { name, gap } = place;
  const warned = gap?.state === 'needs-reconnect' || place.problem;
  return (
    <ConnectorRow
      icon={place.place}
      name={name}
      status={
        <>
          <Connected />
          {warned && <Warned>Not all of it</Warned>}
        </>
      }
      aside={peopleWords(place)}
      control={
        <Switch
          aria-label={`Asks from ${name}`}
          checked={place.on}
          disabled={acting || !asks.on}
          onCheckedChange={(on) => void props.onSet(`asks.${place.place}`, on ? 'on' : 'off')}
        />
      }
    >
      <HowToAsk place={place} asks={asks} />
      <div className="space-y-1.5">
        <Muted size="xs">Who can ask. Asks run on this Mac with your access.</Muted>
        <AskersField
          place={place}
          all={asks.askers}
          disabled={acting}
          onChange={(askers) => props.onSet('askers', askers)}
        />
      </div>
      {place.note && <Muted size="xs">{place.note}</Muted>}
      {place.problem && (
        <Muted size="xs">The last look did not read everything: {place.problem}</Muted>
      )}
      {gap && (
        <div className="flex items-center justify-between gap-3">
          <Muted size="xs">
            {place.asks.includes('tickets') ? 'Not pull requests yet' : 'Not tickets yet'}:{' '}
            {gap.reason}.
          </Muted>
          <GapAction gap={gap} project={props.project} onDone={props.onChanged} />
        </div>
      )}
    </ConnectorRow>
  );
}

/** A place that cannot ask yet: why, and the step that puts it right. */
export function NotYetRow(props: {
  place: BotPlace & BotPlaceGap;
  project: string;
  onChanged: () => unknown;
}) {
  const { place } = props;
  const words =
    place.state === 'needs-reconnect' ? (
      <Warned>Needs a reconnect</Warned>
    ) : place.state === 'not-connected' && place.connect ? (
      'Not connected'
    ) : (
      place.reason
    );
  return (
    <UnconnectedRow icon={place.place} name={place.name} status={words}>
      <GapAction gap={place} project={props.project} onDone={props.onChanged} />
    </UnconnectedRow>
  );
}
