import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { cn } from '@/lib/utils';
import { type Place, shortPlace } from '../threads/threadPlace';
import { Entry } from './Entry';
import { LineCard } from './LineCard';
import { PlaceTag } from './PlaceTag';

/** Its border as a card, and its icon's colour. */
const LOOKS = {
  agent: { card: 'border-state-working/50', icon: 'text-state-working' },
  draft: { card: 'border-dashed border-state-waiting/60', icon: 'text-state-waiting' },
} as const;

/**
 * What only I see: a finding, my draft or an answer. A card on its lines, or an entry in the card of
 * the thread it answers.
 */
export function NoteCard(props: {
  /** What it is, for readers: `Finding`. */
  name: string;
  place: Place;
  /** It is on no line, so it says its own place. */
  placed?: boolean;
  look: keyof typeof LOOKS;
  icon: LucideIcon;
  title: ReactNode;
  /** At the end of its head. */
  end?: ReactNode;
  selected?: boolean;
  inThread?: boolean;
  children: ReactNode;
}) {
  const { icon: Icon, inThread } = props;
  const { card, icon } = LOOKS[props.look];
  const label = `${props.name}, ${shortPlace(props.place)}`;
  const head = (
    <>
      <span className="font-semibold first-letter:uppercase">{props.title}</span>
      {!inThread && <PlaceTag place={props.place} placed={props.placed} />}
      <span className="ml-auto flex shrink-0 items-center text-muted-foreground text-xs">
        {props.end}
      </span>
    </>
  );
  if (inThread)
    return (
      <article aria-label={label}>
        <Entry face={<PersonAvatar icon={Icon} size="lg" />} head={head}>
          {props.children}
        </Entry>
      </article>
    );
  return (
    <LineCard
      label={label}
      selected={props.selected}
      className={card}
      head={
        <>
          <Icon aria-hidden className={cn('size-4 shrink-0', icon)} />
          {head}
        </>
      }
    >
      <div className="min-w-0">{props.children}</div>
    </LineCard>
  );
}
