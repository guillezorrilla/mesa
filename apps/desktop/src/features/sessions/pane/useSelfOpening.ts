import type { TreeRow } from '@mesa/core';
import { exited } from '@mesa/core/browser';
import { useEffect, useEffectEvent } from 'react';
import { useBotsTourContext } from '@/features/bots/tour/useBotsTour';
import type { useSidePanel } from './useSidePanel';

/** Opens the panels that show by themselves: a bot's, a shared conversation, the bots tour's. */
export function useSelfOpening(props: {
  row: TreeRow | undefined;
  /** The bot whose session it is. */
  bot: { name: string } | undefined;
  side: ReturnType<typeof useSidePanel>;
  chat: boolean;
  narrow: boolean;
}) {
  const { row, bot, side, chat, narrow } = props;
  // A bot's chat opens with its panel beside it, once: closed, it stays closed. A narrow window's
  // pane would cover the chat.
  const greets = Boolean(bot && row?.managed && row.home && !side.current && !narrow);
  const greet = useEffectEvent(() => side.show('bot'));
  useEffect(() => {
    if (greets) greet();
  }, [greets]);
  // So does a terminal that goes on from a share: the shared conversation is nowhere else in it.
  const shares = Boolean(
    row?.managed && row.shareFiles && !exited(row) && !chat && !side.current && !narrow,
  );
  const share = useEffectEvent(() => side.show('shared'));
  useEffect(() => {
    if (shares) share();
  }, [shares]);
  // The bots tour is in that panel: it opens there also when the panel was closed before.
  const touring = Boolean(useBotsTourContext()?.stepOf(bot?.name) && row?.managed && row.home);
  useEffect(() => {
    if (touring) greet();
  }, [touring]);
}
