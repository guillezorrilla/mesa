import type { BotAsks, BotPlace } from '@mesa/core';
import { AskLine } from './AskLine';
import { wordsOf } from './placeWords';

/** The words that ask the bot in `place`, each with Copy. */
export function HowToAsk({ place, asks }: { place: BotPlace; asks: BotAsks }) {
  const { ticket, label } = wordsOf(place.place);
  const tickets = place.asks.includes('tickets');
  const on = [tickets && ticket, place.asks.includes('pull-requests') && 'a pull request'];
  return (
    <ul aria-label={`How to ask on ${place.name}`} className="space-y-1.5">
      {tickets && <AskLine before={`${label} ${ticket}`} words={asks.label} />}
      <AskLine
        before={`Comment on ${on.filter(Boolean).join(' or ')}:`}
        words={asks.mention}
        after=" and what you ask"
      />
    </ul>
  );
}
