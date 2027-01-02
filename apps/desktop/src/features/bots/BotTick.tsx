import type { Bot } from '@mesa/core';
import type { ComponentProps, ReactNode } from 'react';
import { Checkbox } from '@/components/ui/checkbox';
import { BotAvatar } from './avatar/BotAvatar';
import { botLabel } from './botName';

/** One bot of a list to tick several from; `children` is what stands at its end. */
export function BotTick({
  bot,
  children,
  ...box
}: { bot: Bot; children: ReactNode } & ComponentProps<typeof Checkbox>) {
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: the checkbox is the control
    <label className="flex items-center gap-2.5 py-1 text-sm has-disabled:text-muted-foreground">
      <Checkbox {...box} />
      <BotAvatar avatar={bot.avatar} size={24} />
      <span className="min-w-0 flex-1 truncate">{botLabel(bot.name)}</span>
      {children}
    </label>
  );
}
