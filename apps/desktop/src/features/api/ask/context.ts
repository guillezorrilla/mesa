import type { ApiAsk, ApiAsked, ApiAttachment } from '@mesa/core/browser';
import type { Conversation, Thread } from './threads';

/** Only completed turns in this agent transcript since its last compaction can supply context. */
export function knownContext(
  conversation: Conversation,
  agentSessionId: string | undefined,
  attached: (kind: ApiAttachment['kind']) => boolean,
): Pick<ApiAsk, 'known' | 'knownRevision'> {
  const previous = conversation.turns.at(-1);
  if (!previous?.reply || previous.stopped || previous.agentSessionId !== agentSessionId) return {};
  const parts = new Map<ApiAttachment['kind'], ApiAttachment>();
  for (const turn of conversation.turns.slice(conversation.compacted ?? 0)) {
    if (turn.agentSessionId !== agentSessionId) continue;
    for (const part of turn.attachments) {
      // Even an interrupted prompt may have replaced the agent's copy.
      if (!turn.reply || turn.stopped) parts.delete(part.kind);
      else if (attached(part.kind)) parts.set(part.kind, part);
    }
  }
  return parts.size
    ? {
        known: [...parts.values()],
        knownRevision: parts.has('project') ? previous.revision : undefined,
      }
    : {};
}

/** A session cannot forget a part it read. Keep its turns and move the draft to a fresh session. */
export function withoutContext(
  thread: Thread,
  part: ApiAttachment['kind'],
  project: string,
): Partial<Thread> {
  return {
    active: undefined,
    project,
    ...(part === 'project' ? {} : { detached: [...thread.detached, part], location: 'main' }),
  };
}

/** Check again before handing a reviewed message to a session, even if the file count is unchanged. */
export function matchesPreview(preview: ApiAsked | undefined, current: ApiAsked) {
  return (
    !!preview &&
    preview.revision === current.revision &&
    JSON.stringify(preview.attachments) === JSON.stringify(current.attachments)
  );
}
