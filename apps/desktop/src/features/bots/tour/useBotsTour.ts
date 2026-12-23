import type { Config } from '@mesa/core';
import { createContext, useContext, useState } from 'react';
import { useCall, useRun } from '@/lib/calls/useCommand';
import type { Bots } from '../useBots';

/** The steps after the welcome, in order: the first in New bot, the rest in the bot's panel. */
export const TOUR_STEPS = ['make', 'chat', 'schedule', 'slack', 'events'] as const;
export type TourStep = (typeof TOUR_STEPS)[number];

/** What New bot was on when the person left it to connect something. */
type Left = { template?: string; project: string };
type At = { step: TourStep; bot?: string; left?: Left };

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
  const call = useCall();
  /** A project whose pull requests Mesa can read, where a first bot has work from the start. */
  const [connected, setConnected] = useState<string>();
  /** Closed here: the saved answer takes a moment to be read again. */
  const [closed, setClosed] = useState(false);
  const [asked, setAsked] = useState(false);
  const [now, setAt] = useState<At>();
  // A bot removed on the way takes its tour with it.
  const at = now?.bot && bots.bots && !bots.named(now.bot) ? undefined : now;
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
    /** Shown, or about to be once the bots are read: another offer waits for it. */
    busy: at !== undefined || asked || (pending && !closed && allowed),
    step: at?.step,
    existing,
    connected,
    /** The step the tour is on in the panel of the bot `name`. */
    stepOf: (name: string | undefined) => (name && at?.bot === name ? at.step : undefined),
    open: () => {
      setAt(undefined);
      setAsked(true);
    },
    dismiss: answer,
    start: () => {
      answer();
      if (existing) {
        setAt({ step: 'chat', bot: existing });
        void bots.openChat(existing);
      } else {
        setAt({ step: 'make' });
        bots.openDialog({ kind: 'new' });
        void call('prs.setup', {}).then((read) => {
          if (read.ok) setConnected(read.data.find(({ state }) => state === 'ready')?.project);
        });
      }
    },
    /** Whether New bot waits while the person connects something on another screen. */
    away: at?.left !== undefined,
    leave: (left: Left) => setAt({ step: 'make', left }),
    back: () => {
      setAt({ step: 'make' });
      bots.openDialog({ kind: 'new', ...at?.left });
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
