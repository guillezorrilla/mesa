import type { Config } from '@mesa/core';
import { createContext, useContext, useState } from 'react';
import { useRun } from '@/lib/useCommand';
import type { Bots } from '../useBots';

/** The steps after the welcome, in order: the first in New bot, the rest in the bot's panel. */
export const TOUR_STEPS = ['make', 'chat', 'schedule', 'slack', 'events'] as const;
export type TourStep = (typeof TOUR_STEPS)[number];

/**
 * The bots tour (CONTEXT.md): offered once while `onboarding.botsTour` is pending, and again from
 * Settings. It makes the first bot in the real New bot, then walks through that bot's own panel.
 * Where it is lives only here, so closing the app ends it.
 */
export function useBotsTour(props: {
  bots: Bots;
  config: Config | undefined;
  /** False while loading, onboarding, or with no project for a bot to work on. */
  allowed: boolean;
  onSaved: () => void;
}) {
  const { bots, config, allowed, onSaved } = props;
  const run = useRun();
  /** Closed here: the saved answer takes a moment to be read again. */
  const [closed, setClosed] = useState(false);
  const [asked, setAsked] = useState(false);
  const [at, setAt] = useState<{ step: TourStep; bot?: string }>();
  const pending = config?.onboarding?.botsTour === 'pending';
  const answer = () => {
    setClosed(true);
    setAsked(false);
    if (pending)
      void run('config.set', { path: 'onboarding.botsTour', value: 'dismissed' }).then(
        (saved) => saved && onSaved(),
      );
  };
  /** A bot there is already shows the rest; a paused one starts nothing. */
  const existing = bots.bots?.find((bot) => !bot.paused)?.name;
  return {
    /** Whether the welcome shows. */
    welcome: !at && !!bots.bots && (asked || (pending && !closed && allowed)),
    active: at !== undefined,
    step: at?.step,
    existing,
    /** The step the tour is on in the panel of the bot `name`. */
    stepOf: (name: string | undefined) => (name && at?.bot === name ? at.step : undefined),
    open: () => setAsked(true),
    dismiss: answer,
    start: () => {
      answer();
      if (existing) {
        setAt({ step: 'chat', bot: existing });
        void bots.openChat(existing);
      } else {
        setAt({ step: 'make' });
        bots.openDialog({ kind: 'new' });
      }
    },
    /** New bot made `name` while the tour waited for it. */
    made: (name: string) =>
      setAt((now) => (now?.step === 'make' ? { step: 'chat', bot: name } : now)),
    go: (step: TourStep) => setAt((now) => now && { ...now, step }),
    end: () => setAt(undefined),
  };
}
export type BotsTour = ReturnType<typeof useBotsTour>;

/** The app's one tour; none outside the app. */
export const BotsTourContext = createContext<BotsTour | undefined>(undefined);
export const useBotsTourContext = () => useContext(BotsTourContext);
