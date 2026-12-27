import type { ChatFileEdit, ChatItem } from '@mesa/core';
import { sumFileEdits } from '@mesa/core/browser';

export type TurnFile = ChatFileEdit & { preview?: string[] };

/**
 * The files each turn of `messages` (oldest first) changed, by the item that closes the turn: the
 * last before the person's next prompt or command, or the last of all while the turn runs. A file
 * edited in two runs of a turn shows once, its lines summed; a turn that edited none is left out.
 */
export function turnEdits(messages: readonly ChatItem[]): Map<ChatItem, TurnFile[]> {
  const turns = new Map<ChatItem, TurnFile[]>();
  let edits: ChatFileEdit[] = [];
  const previews = new Map<string, string[]>();
  const close = (last: ChatItem | undefined) => {
    if (last && edits.length) {
      turns.set(
        last,
        sumFileEdits(edits).map((file) => {
          const preview = previews.get(file.path);
          return preview ? { ...file, preview } : file;
        }),
      );
    }
    previews.clear();
    edits = [];
  };
  messages.forEach((item, index) => {
    if (item.from === 'you' || item.from === 'command') close(messages[index - 1]);
    if (item.from === 'steps') {
      edits.push(...(item.edits ?? []));
      for (const step of item.steps) {
        if (step.status === 'failed' || !step.target || !step.hunk?.length) continue;
        const lines = previews.get(step.target) ?? [];
        for (const line of step.hunk) lines.push(line);
        previews.set(step.target, lines);
      }
    }
  });
  close(messages.at(-1));
  return turns;
}
