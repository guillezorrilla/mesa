import type { ApiAsked, ApiAttachment } from '@mesa/core/browser';
import { expect, test } from 'vitest';
import { knownContext, matchesPreview, withoutContext } from './context';
import type { Conversation, Thread, Turn } from './threads';

const attachments: ApiAttachment[] = [
  { kind: 'request', text: 'POST /orders\nBody shape: {"quantity":"<string>"}' },
  { kind: 'response', text: 'HTTP 422\nquantity: int_type' },
  { kind: 'project', text: 'Project: pier\nUncommitted files: 1' },
];
const turn: Turn = {
  id: 'first',
  kind: 'investigate',
  question: 'Why?',
  prompt: 'Why?',
  attachments,
  reused: [],
  agentSessionId: 'fake',
  revision: 'abc+before',
  reply: 'quantity must be an integer. You sent a string. Send 1 instead.',
};
const conversation: Conversation = {
  session: 'dock',
  project: 'pier',
  runsWith: { agent: 'codex', model: 'fake' },
  turns: [turn],
};

test('investigate retest scopes reuse to completed turns and restores context after stop or compaction', () => {
  const all = () => true;
  expect(knownContext(conversation, 'fake', all)).toEqual({
    known: attachments,
    knownRevision: 'abc+before',
  });
  expect(knownContext(conversation, 'fresh', all)).toEqual({});
  expect(knownContext({ ...conversation, compacted: 1 }, 'fake', all)).toEqual({});
  const stopped = { ...turn, stopped: true };
  expect(knownContext({ ...conversation, turns: [stopped] }, 'fake', all)).toEqual({});
  const follow = { ...turn, id: 'second', attachments: attachments.slice(1) };
  expect(knownContext({ ...conversation, turns: [stopped, follow] }, 'fake', all).known).toEqual(
    follow.attachments,
  );
  expect(knownContext(conversation, 'fake', (kind) => kind !== 'project')).toEqual({
    known: attachments.slice(0, 2),
  });
});

test('investigate retest preserves the draft and original turn on removal and refuses stale evidence', () => {
  const thread: Thread = {
    id: 1,
    kind: 'ask',
    drafts: { ask: 'Why?' },
    detached: [],
    runsWith: conversation.runsWith,
    active: conversation.session,
    conversations: [conversation],
  };
  const fresh = { ...thread, ...withoutContext(thread, 'response', 'pier') };
  expect(fresh.active).toBeUndefined();
  expect(fresh.detached).toEqual(['response']);
  expect(fresh.location).toBe('main');
  expect(fresh.drafts).toEqual(thread.drafts);
  expect(fresh.conversations[0]?.turns[0]?.attachments).toEqual(attachments);
  const preview: ApiAsked = {
    attachments,
    revision: 'abc+before',
    finding: null,
    suggestion: '',
    prompt: null,
  };
  expect(matchesPreview(preview, { ...preview, prompt: 'Why?' })).toBe(true);
  expect(matchesPreview(preview, { ...preview, revision: 'abc+after' })).toBe(false);
  expect(matchesPreview(preview, { ...preview, attachments: attachments.slice(1) })).toBe(false);
});

test('investigate retest invalidates only the parts an interrupted replacement may have changed', () => {
  const replacement: Turn = {
    ...turn,
    id: 'replacement',
    attachments: [{ kind: 'request', text: 'POST /returns' }],
  };
  const detached = { ...turn, id: 'detached', attachments: [] };
  for (const interrupted of [
    { ...replacement, stopped: true },
    { ...replacement, reply: undefined },
  ]) {
    const turns = [turn, interrupted, detached];
    expect(knownContext({ ...conversation, turns }, 'fake', () => true)).toEqual({
      known: attachments.slice(1),
      knownRevision: turn.revision,
    });
  }
});
