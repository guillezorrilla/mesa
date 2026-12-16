import type { BotAsks, BotPlace } from '@mesa/core';
import { Copy } from 'lucide-react';
import { IconButton } from '@/components/IconButton';
import { useToast } from '@/components/Toast';
import { usePlatform } from '@/lib/MesaRoot';
import { wordsOf } from './placeWords';

/** The words that ask the bot in `place`, each with Copy. */
export function HowToAsk({ place, asks }: { place: BotPlace; asks: BotAsks }) {
  const { clipboard } = usePlatform();
  const toast = useToast();
  const { ticket, label } = wordsOf(place.place);
  const tickets = place.asks.includes('tickets');
  const on = [tickets && ticket, place.asks.includes('pull-requests') && 'a pull request'];
  const line = (before: string, words: string, after?: string) => (
    <li className="flex items-center gap-2 rounded-md bg-muted/60 py-1 pr-1 pl-2.5 text-xs">
      <span className="min-w-0 flex-1">
        {before} <code className="break-words font-medium font-mono">{words}</code>
        {after}
      </span>
      <IconButton
        label={`Copy ${words}`}
        icon={Copy}
        size="icon-xs"
        onClick={() =>
          void clipboard.write(words).then(() => toast(`Copied ${words}`, 'confirmation'))
        }
      />
    </li>
  );
  return (
    <ul aria-label={`How to ask on ${place.name}`} className="space-y-1.5">
      {tickets && line(`${label} ${ticket}`, asks.label)}
      {line(`Comment on ${on.filter(Boolean).join(' or ')}:`, asks.mention, ' and what you ask')}
    </ul>
  );
}
