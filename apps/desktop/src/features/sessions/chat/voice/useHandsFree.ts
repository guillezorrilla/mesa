import { useEffect, useEffectEvent, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { needsClick } from './needsClick';
import { useListening } from './useListening';

/** How long a sent message may go without the agent at work before it listens again. */
const NO_TURN_MS = 30_000;

export type HandsFreePhase = 'blocked' | 'speaking' | 'waiting' | 'held' | 'listening';

/**
 * A conversation by voice: it listens, sends after a pause, and once the reply was read listens
 * again. It only ever sends a message: a prompt of the agent waits for a click, and so does what may
 * be a yes to a question of the last reply, left in the message box. The window hidden or the Mac
 * locked ends it.
 */
export function useHandsFree(chat: {
  /** The agent waits on a prompt's answer. */
  blocked: boolean;
  working: boolean;
  speaking: boolean;
  /** The message box holds something. */
  drafted: boolean;
  /** What the last reply says. */
  reply: string | undefined;
  /** Puts a text in the message box, and sends what is in it. */
  write: (text: string) => void;
  send: () => void;
  onEnd: () => void;
}) {
  const { voice } = usePlatform();
  const toast = useToast();
  const [on, setOn] = useState(false);
  const [awaiting, setAwaiting] = useState(false);
  const { blocked, working, speaking, drafted } = chat;
  const phase: HandsFreePhase = blocked
    ? 'blocked'
    : speaking
      ? 'speaking'
      : working || awaiting
        ? 'waiting'
        : drafted
          ? 'held'
          : 'listening';
  const end = (why?: string) => {
    setOn(false);
    setAwaiting(false);
    chat.onEnd();
    if (why) toast(why, 'alert');
  };
  const heard = useListening(on && phase === 'listening', {
    onSaid: (text) => {
      chat.write(text.trim());
      if (needsClick(text, chat.reply)) return;
      setAwaiting(true);
      chat.send();
    },
    onFailed: end,
  });
  useEffect(() => {
    if (!awaiting || working) return;
    const gone = window.setTimeout(() => setAwaiting(false), NO_TURN_MS);
    return () => window.clearTimeout(gone);
  }, [awaiting, working]);
  const away = useEffectEvent((why: string) => end(why));
  useEffect(() => {
    if (!on) return;
    const hidden = () => document.hidden && away('Hands-free ended: the window was hidden.');
    document.addEventListener('visibilitychange', hidden);
    let over = false;
    let unlisten: (() => void) | undefined;
    void voice
      .onLocked(() => !over && away('Hands-free ended: the Mac was locked.'))
      .then((stop) => {
        if (over) stop();
        else unlisten = stop;
      });
    return () => {
      over = true;
      document.removeEventListener('visibilitychange', hidden);
      unlisten?.();
    };
  }, [on, voice]);
  return {
    on,
    phase,
    heard,
    start: () => setOn(true),
    end: () => end(),
    /** The reply it waited for is there. */
    answered: () => setAwaiting(false),
  };
}

export type HandsFree = ReturnType<typeof useHandsFree>;
