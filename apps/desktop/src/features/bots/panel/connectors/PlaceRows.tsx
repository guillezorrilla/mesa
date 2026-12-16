import type { BotAsks, BotPlace, BotPlaceGap } from '@mesa/core';
import { ChevronDown, ChevronRight, CircleCheck, TriangleAlert } from 'lucide-react';
import { useId, useState } from 'react';
import { Muted } from '@/components/Muted';
import { Switch } from '@/components/ui/switch';
import { SOURCE_MARKS } from '@/features/sources/sourceMarks';
import { AskersField } from './AskersField';
import { GapAction } from './GapAction';
import { HowToAsk } from './HowToAsk';
import { peopleWords } from './placeWords';

function PlaceIcon({ place }: { place: BotPlace['place'] }) {
  const { icon: Icon, tint } = SOURCE_MARKS[place];
  return <Icon aria-hidden className={`size-4 shrink-0 ${tint}`} />;
}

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
  const [open, setOpen] = useState(false);
  const id = useId();
  const Chevron = open ? ChevronDown : ChevronRight;
  const warned = gap?.state === 'needs-reconnect' || place.problem;
  return (
    <li data-testid="connector-row">
      <div className="relative flex min-h-12 items-center gap-2.5 px-3 hover:bg-accent/40">
        <PlaceIcon place={place.place} />
        <button
          type="button"
          aria-expanded={open}
          aria-controls={id}
          className="flex min-w-0 flex-1 flex-wrap items-center gap-x-2.5 py-2 text-left text-sm outline-none after:absolute after:inset-0 focus-visible:after:ring-[3px] focus-visible:after:ring-ring/50 focus-visible:after:ring-inset"
          onClick={() => setOpen(!open)}
        >
          <span className="font-medium">{name}</span>
          <span className="flex items-center gap-1 text-state-idle text-xs">
            <CircleCheck aria-hidden className="size-3.5" /> Connected
          </span>
          {warned && (
            <span className="flex items-center gap-1 text-state-waiting text-xs">
              <TriangleAlert aria-hidden className="size-3.5" /> Not all of it
            </span>
          )}
          <span className="ml-auto text-muted-foreground text-xs">{peopleWords(place)}</span>
        </button>
        <Switch
          aria-label={`Asks from ${name}`}
          className="z-10"
          checked={place.on}
          disabled={acting || !asks.on}
          onCheckedChange={(on) => void props.onSet(`asks.${place.place}`, on ? 'on' : 'off')}
        />
        <Chevron aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      </div>
      {open && (
        <div id={id} className="space-y-3 px-3 pt-1 pb-3.5 pl-[38px]">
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
        </div>
      )}
    </li>
  );
}

/** A place that cannot ask yet: why, and the step that puts it right. */
export function NotYetRow(props: {
  place: BotPlace & BotPlaceGap;
  project: string;
  onChanged: () => unknown;
}) {
  const { place } = props;
  const broken = place.state === 'needs-reconnect';
  const words = broken
    ? 'Needs a reconnect'
    : place.state === 'not-connected' && place.connect
      ? 'Not connected'
      : place.reason;
  return (
    <li data-testid="connector-row" className="flex min-h-12 items-center gap-2.5 px-3 py-2">
      <PlaceIcon place={place.place} />
      <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-2.5">
        <span className="font-medium text-sm">{place.name}</span>
        <span
          className={`flex items-center gap-1 text-xs ${broken ? 'text-state-waiting' : 'text-muted-foreground'}`}
        >
          {broken && <TriangleAlert aria-hidden className="size-3.5 shrink-0" />}
          {words}
        </span>
      </div>
      <GapAction gap={place} project={props.project} onDone={props.onChanged} />
    </li>
  );
}
