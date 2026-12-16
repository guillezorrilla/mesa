import type { BotRuns } from '@mesa/core';
import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { Muted } from '@/components/Muted';
import { Switch } from '@/components/ui/switch';
import { costWords, runWords } from '../runWords';

/** One way the bot wakes by itself: its name, how it is doing, its weekly cost and its switch. */
export function WakeRow(props: {
  icon: LucideIcon;
  name: string;
  /** The rule as a sentence. */
  sentence?: string;
  /** Beside the name: how often, or on which day. */
  control?: ReactNode;
  runs: BotRuns;
  on: boolean;
  disabled: boolean;
  onSwitch: (on: boolean) => void;
}) {
  const cost = costWords(props.runs);
  return (
    <li className="flex gap-2.5 px-3 py-2.5 text-sm">
      <props.icon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      <div className="min-w-0 flex-1 space-y-0.5">
        <div className="flex min-h-5 flex-wrap items-center gap-x-2 gap-y-1">
          <span className="min-w-0 truncate font-medium" title={props.name}>
            {props.name}
          </span>
          {props.control}
        </div>
        {props.sentence && <p className="text-xs">{props.sentence}</p>}
        <Muted size="xs">
          {[(props.on || props.runs.last) && runWords(props.runs, Date.now()), cost]
            .filter(Boolean)
            .join(' · ') || 'Off'}
        </Muted>
      </div>
      <Switch
        aria-label={props.name}
        checked={props.on}
        disabled={props.disabled}
        onCheckedChange={props.onSwitch}
      />
    </li>
  );
}
