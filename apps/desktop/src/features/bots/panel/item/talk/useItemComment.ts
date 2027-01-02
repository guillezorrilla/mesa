import type { ChatAttachment } from '@mesa/core';
import { useAttachments } from '@/features/sessions/chat/composer/useAttachments';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { readKept, useKeptLive, writeKept } from '@/lib/keptValue';
import { botLabel } from '../../../botName';
import type { BotWork } from '../../useBotWork';

type Draft = { text: string; files: readonly ChatAttachment[] };
const EMPTY: Draft = { text: '', files: [] };

const keyOf = (id: string) => `mesa.bots.item.${id}.comment`;
const draftOf = (kept: string | undefined): Draft => {
  try {
    return { ...EMPTY, ...(JSON.parse(kept ?? '{}') as Partial<Draft>) };
  } catch {
    return EMPTY;
  }
};
const isEmpty = ({ text, files }: Draft) => !text && !files.length;

/** Whether a comment typed on the item `id` waits to be sent. */
export const useCommentKept = (id: string) => Boolean(useKeptLive(keyOf(id)));

/** What the person writes on the item `id`, with its files, kept until it is sent, and its send. */
export function useItemComment(work: BotWork, id: string) {
  const run = useRun();
  const { act, acting } = useAct();
  const key = keyOf(id);
  const kept = useKeptLive(key);
  const draft = draftOf(kept);
  // A file may be ready only after more was typed.
  const update = (change: Partial<Draft>) => {
    const next = { ...draftOf(readKept(key)), ...change };
    writeKept(key, isEmpty(next) ? undefined : JSON.stringify(next));
  };
  const attachments = useAttachments(
    id,
    'item',
    (files) => {
      const all = [...draftOf(readKept(key)).files, ...files];
      update({
        files: all.filter((file, at) => all.findIndex((f) => f.path === file.path) === at),
      });
      return true;
    },
    true,
  );
  const label = botLabel(work.bot.name);
  const ready = (draft.text.trim() !== '' || draft.files.length > 0) && !attachments.pending;
  const send = () =>
    void act(async () => {
      if (!ready) return undefined;
      const files = draft.files.map(({ path }) => path);
      const said = await run('bots.itemComment', { id, text: draft.text, files });
      if (!said) return undefined;
      // What was typed meanwhile is the next comment.
      if (readKept(key) === kept) update(EMPTY);
      await work.refresh();
      if (said.warning) return { text: said.warning, tone: 'alert' };
      if (said.comment.waiting === 'paused')
        return { text: `${label} gets your comment when it resumes.`, tone: 'confirmation' };
      return undefined;
    });
  return { label, ...draft, update, attachments, send, acting, ready };
}
