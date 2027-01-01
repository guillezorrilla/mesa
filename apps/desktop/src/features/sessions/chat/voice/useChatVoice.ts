import type { SessionChat } from '@mesa/core';
import { createContext, type RefObject, useEffect, useEffectEvent } from 'react';
import { useKeptLive, writeKept } from '@/lib/keptValue';
import { draftHeld } from '../composer/useDraft';
import { useEscape } from './useEscape';
import { useHandsFree } from './useHandsFree';
import { useNewReply } from './useNewReply';
import { useReader } from './useReader';

/**
 * A bot's chat by voice, all off until the person turns it on: a reply read aloud, Speak replies for
 * this chat, and hands-free.
 */
export function useChatVoice(props: {
  sessionId: string;
  /** Only a bot's chat has it. */
  available: boolean;
  chat: SessionChat | undefined;
  working: boolean;
  sending: boolean;
  blocked: boolean;
  /** Where the message box keeps its draft. */
  draftKey: string;
  insert: RefObject<((text: string) => void) | null>;
  field: RefObject<HTMLTextAreaElement | null>;
}) {
  const { chat, working } = props;
  const key = `mesa.speak.${props.sessionId}`;
  const replies = useKeptLive(key) === 'on';
  const drafted = draftHeld(useKeptLive(props.draftKey));
  const reader = useReader();
  const handsFree = useHandsFree({
    blocked: props.blocked,
    working: working || props.sending,
    speaking: reader.reading !== undefined,
    drafted,
    // The last it said, whatever row came after.
    reply: chat?.messages.filter((each) => each.from === 'agent').at(-1)?.text,
    write: (text) => props.insert.current?.(text),
    // Once the box has drawn the text; it sends nothing while a prompt waits for an answer.
    send: () => requestAnimationFrame(() => props.field.current?.form?.requestSubmit()),
    onEnd: reader.stop,
  });
  useNewReply(chat?.messages, working, (reply) => {
    handsFree.answered();
    if (props.available && (replies || handsFree.on)) reader.read(reply);
  });
  useEscape(handsFree.on || reader.reading !== undefined, () =>
    handsFree.on ? handsFree.end() : reader.stop(),
  );
  // A run shown in its place or an ended session takes the bar away, so the microphone goes too.
  const leave = useEffectEvent(() => handsFree.end());
  useEffect(() => {
    if (!props.available) leave();
  }, [props.available]);
  if (!props.available) return null;
  return {
    reader,
    handsFree,
    replies,
    speakReplies: (on: boolean) => {
      writeKept(key, on ? 'on' : undefined);
      if (!on) reader.stop();
    },
  };
}

/** The voice of the chat around it; none when it is not a bot's. */
export const VoiceContext = createContext<ReturnType<typeof useChatVoice>>(null);
