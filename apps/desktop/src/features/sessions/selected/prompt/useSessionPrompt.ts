import type { ChatQueued, SessionImage } from '@mesa/core';
import { type RefObject, useState } from 'react';
import { type Message, warningOf } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useCall } from '@/lib/calls/useCommand';
import { guardrailOf } from '../../dialogs/GuardrailDialog';
import type { OpenDialog } from '../../dialogs/SessionDialogs';
import { useAskMentioned } from '../../mention/useAskMentioned';
import type { SessionAct } from '../../useSessionAct';

/** A prompt the app typed into a session, and when (Date.now()). */
export type ChatSubmission = {
  action: 'send' | 'steer' | 'queue';
  message: ChatQueued;
  mentionText: string;
  accepted: () => void;
};
export type SendChat = (
  prompt: string,
  form: HTMLFormElement,
  image?: SessionImage,
  submission?: ChatSubmission,
) => void;

export type SentPrompt = { id: string; sendId?: string; prompt: string; at: number };

/**
 * The selected session's prompt: the image picked to send with it, kept only while its session
 * stays selected, the Send that delivers either, and the last text prompt sent (Chat's "Sending").
 */
export function useSessionPrompt({
  act,
  selectedSession,
  selectionVersion,
  openDialog,
  closeDialog,
}: {
  act: SessionAct;
  selectedSession?: string;
  selectionVersion: RefObject<number>;
  openDialog: (dialog: OpenDialog) => void;
  closeDialog: () => void;
}) {
  const call = useCall();
  const platform = usePlatform();
  const askMentioned = useAskMentioned();
  const [image, setImage] = useState<SessionImage>();
  const [sent, setSent] = useState<SentPrompt>();
  /** Why the last prompt to a session was not sent, which Chat says beside its composer. */
  const [refused, setRefused] = useState<{ id: string; text: string }>();
  if (image && image.session !== selectedSession) setImage(undefined);
  /**
   * Sends a prompt. The guardrail's ask opens its dialog, whose Send anyway sends it again with
   * `yes`; its block is said in the toast and in `refused`, with no way past it here (--force is
   * the CLI's).
   */
  const send = (
    id: string,
    prompt: string,
    form: HTMLFormElement,
    yes = false,
    attachment?: SessionImage,
    submission?: ChatSubmission,
  ) =>
    act(async (): Promise<Message | undefined> => {
      setRefused(undefined);
      // Shown in the chat at once, before the CLI answers; taken back below when it is not sent.
      const shown =
        attachment || submission?.action === 'queue'
          ? undefined
          : { id, prompt, at: Date.now(), sendId: submission?.message.id };
      if (shown) setSent(shown);
      const sent = submission
        ? await call('chat.submit', {
            session: id,
            action: submission.action,
            message: submission.message,
            yes,
          })
        : attachment
          ? await call('image.send', { image: attachment, note: prompt, yes })
          : await call('sessions.send', { id, prompt, yes });
      if (sent.ok) {
        if (submission) {
          if (!('id' in sent.data) || sent.data.id !== submission.message.id)
            return {
              text: 'Chat did not confirm this message. Check the conversation before sending again.',
              tone: 'alert',
            };
          submission.accepted();
        } else form.reset();
        if (attachment) setImage(undefined);
        closeDialog();
        if (submission?.action === 'queue') return warningOf(sent.data);
        const asked = await askMentioned(id, submission?.mentionText ?? prompt);
        if (
          'waiting' in sent.data &&
          (sent.data.waiting === 'hook' || sent.data.waiting === 'uncertain')
        ) {
          setSent((last) => (last === shown ? undefined : last));
          return warningOf(sent.data);
        }
        if ('waiting' in sent.data && sent.data.waiting === 'paused') {
          setSent((last) => (last === shown ? undefined : last));
          const held = 'This bot is paused: it gets this once you resume it.';
          return {
            text: asked ? `${held} ${asked.text}` : held,
            tone: asked?.tone ?? 'confirmation',
          };
        }
        return asked ?? warningOf(sent.data);
      }
      const { error } = sent;
      setSent((last) => (last === shown ? undefined : last));
      const check = guardrailOf(error);
      if (check?.verdict === 'ask' && !yes) {
        openDialog({ kind: 'guardrail', id, prompt, form, check, image: attachment, submission });
        return undefined;
      }
      closeDialog();
      const text = check ? `Not sent to ${id}: ${check.reason}` : error.message;
      setRefused({ id, text });
      return { text, tone: 'alert' };
    });
  const pickImage = (id: string) =>
    act(async (): Promise<Message | undefined> => {
      const version = selectionVersion.current;
      const path = await platform.pickFile();
      if (!path || version !== selectionVersion.current) return undefined;
      const preview = await call('image.preview', { id, path });
      if (version !== selectionVersion.current) return undefined;
      if (!preview.ok) return { text: preview.error.message, tone: 'alert' };
      setImage(preview.data);
      return undefined;
    });
  return { image, clearImage: () => setImage(undefined), send, pickImage, sent, refused };
}

/** What `useSessionPrompt` returns. */
export type SessionPrompt = ReturnType<typeof useSessionPrompt>;
