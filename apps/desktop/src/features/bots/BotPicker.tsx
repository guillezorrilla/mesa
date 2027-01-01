import type { Bot } from '@mesa/core';
import { UserRound } from 'lucide-react';
import { type ReactNode, useId } from 'react';
import { Muted } from '@/components/text/Muted';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { BotAvatar } from './avatar/BotAvatar';
import { botLabel } from './botName';

/** The person among the bots to pick from: no bot has this name, as one is a slug. */
export const ME = '@me';

/** One of the bots, or the person: a row each, with its project and whether it is paused. */
export function BotPicker(props: {
  label: string;
  bots: readonly Bot[];
  value: string | undefined;
  onChange: (name: string) => void;
  /** Offers the person first, with this under it. */
  me?: string;
  /** A paused one shows, and cannot be picked. */
  awake?: boolean;
}) {
  const row = (name: string, label: string, mark: ReactNode, line: string, off = false) => (
    <Row key={name} name={name} label={label} mark={mark} line={line} off={off} />
  );
  return (
    <RadioGroup
      aria-label={props.label}
      className="-mx-2 max-h-72 gap-0 overflow-y-auto"
      value={props.value ?? ''}
      onValueChange={props.onChange}
    >
      {props.me && row(ME, 'You', <UserRound aria-hidden className="size-5" />, props.me)}
      {props.bots.map((bot) => {
        const where = bot.project ?? 'General';
        return row(
          bot.name,
          botLabel(bot.name),
          <BotAvatar avatar={bot.avatar} size={24} />,
          bot.paused ? `${where}, paused` : where,
          props.awake && Boolean(bot.paused),
        );
      })}
    </RadioGroup>
  );
}

function Row(props: { name: string; label: string; mark: ReactNode; line: string; off: boolean }) {
  const id = useId();
  return (
    <label
      htmlFor={id}
      className="flex items-center gap-3 rounded-md px-2 py-1.5 text-sm hover:bg-accent has-disabled:opacity-50 has-disabled:hover:bg-transparent"
    >
      <RadioGroupItem
        id={id}
        value={props.name}
        disabled={props.off}
        data-testid={`choice-${props.name}`}
      />
      <span className="flex w-6 shrink-0 justify-center">{props.mark}</span>
      <span className="min-w-0 flex-1 truncate">{props.label}</span>
      <Muted size="xs" className="shrink-0">
        {props.line}
      </Muted>
    </label>
  );
}
