import type { ChatAttachment, SessionChat } from '@mesa/core';
import {
  type ClipboardEvent,
  type KeyboardEvent,
  type RefObject,
  use,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
} from 'react';
import { useToast } from '@/components/status/Toast';
import { readKept, useKeptLive, writeKept } from '@/lib/keptValue';
import { MessageContext, type Passage } from '../actions/useMessageActions';

type Paste = { token: string; body: string };
type Draft = {
  text: string;
  files: ChatAttachment[];
  pastes: Paste[];
  quote?: Passage;
  id?: string;
};
const empty: Draft = { text: '', files: [], pastes: [] };
const parse = (value?: string): Draft => {
  try {
    return value ? JSON.parse(value) : empty;
  } catch {
    return empty;
  }
};
const occupied = (d: Draft) => Boolean(d.text.trim() || d.files.length || d.quote);
/** Whether what is kept of a message box holds something to send. */
export const draftHeld = (kept: string | undefined) => occupied(parse(kept));
const code =
  /^\s*(?:import |export |function |class |def |fn |const |let |var |#include |[{}]\s*$|<\/?\w+[^>]*>)/m;
function fence(body: string) {
  if (!code.test(body) || body.trim().startsWith('```')) return body;
  const ticks = '`'.repeat(
    Math.max(3, ...Array.from(body.matchAll(/`+/g), (m) => m[0].length + 1)),
  );
  return `\n${ticks}\n${body}\n${ticks}\n`;
}

export function useDraft(
  session: string,
  field: RefObject<HTMLTextAreaElement | null>,
  chat?: SessionChat,
  resume?: () => void,
) {
  const actions = use(MessageContext);
  const key = actions?.key ?? `mesa.chat.${session}`;
  const stashKey = `${key}.stash`;
  const draft = parse(useKeptLive(key));
  const stash = parse(useKeptLive(stashKey));
  const messages = chat?.messages ?? [];
  // A reply may be lost when the chat closes after submission. Match only this draft.
  const acknowledged = (id?: string) =>
    id &&
    (chat?.queue?.some((q) => q.id === id) ||
      messages.some((m) => m.from !== 'steps' && m.sendId === id))
      ? id
      : undefined;
  const accepted = acknowledged(draft.id);
  const stashed = acknowledged(stash.id);
  useEffect(() => {
    if (accepted && parse(readKept(key)).id === accepted) writeKept(key, undefined);
    if (stashed && parse(readKept(stashKey)).id === stashed) writeKept(stashKey, undefined);
  }, [key, stashKey, accepted, stashed]);
  const [discarded, setDiscarded] = useState<Draft>();
  const [collapsed, collapse] = useState(false);
  const [history, recall] = useState(-1);
  const toast = useToast();
  const raw = useRef(false);
  const put = (value: Draft, store = key) => {
    const data = occupied(value) || value.text ? JSON.stringify(value) : undefined;
    writeKept(store, data);
    if (readKept(store) !== data) {
      toast('Chat storage is full. Keep a copy before leaving.', 'alert');
      return false;
    }
    return true;
  };
  const update = (change: Partial<Draft>) => {
    recall(-1);
    const next = { ...parse(readKept(key)), ...change, id: undefined };
    next.pastes = next.pastes.filter((p) => next.text.includes(p.token));
    return put(next);
  };
  const setText = (text: string) => update({ text });
  const prompt = draft.pastes.reduce(
    (text, p) => text.replaceAll(p.token, () => p.body),
    draft.text,
  );
  const text = draft.quote ? `> ${draft.quote.text.replaceAll('\n', '\n> ')}\n\n${prompt}` : prompt;
  const focus = () => {
    collapse(false);
    requestAnimationFrame(() => field.current?.focus());
  };
  useImperativeHandle(actions?.insert, () => (body) => {
    const current = parse(readKept(key)).text;
    setText(current ? `${current}\n\n${body}` : body);
    focus();
  });
  useImperativeHandle(actions?.compose, () => (quote, action) => {
    if (action === 'continue') {
      if (resume) {
        resume();
        return;
      }
      if (occupied(draft)) {
        toast('Stash the draft before continuing.', 'alert');
        return;
      }
      setText('Continue');
      requestAnimationFrame(() => field.current?.form?.requestSubmit());
    } else {
      update({
        quote,
        text:
          action === 'ask'
            ? `${draft.text}${draft.text ? '\n' : ''}Explain this passage.`
            : draft.text,
      });
      actions?.select(undefined);
    }
    focus();
  });
  const swap = () => {
    if (!occupied(draft) && !occupied(stash)) return;
    if (put(draft, stashKey)) {
      if (!put(stash)) put(stash, stashKey);
      else setDiscarded(undefined);
    }
    recall(-1);
    focus();
  };
  const keys = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    raw.current = e.shiftKey && (e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'v';
    if (e.nativeEvent.isComposing) return false;
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') {
      e.preventDefault();
      e.stopPropagation();
      swap();
      return true;
    }
    if (
      e.shiftKey ||
      e.altKey ||
      e.metaKey ||
      e.ctrlKey ||
      (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') ||
      (draft.text && history < 0) ||
      draft.files.length ||
      draft.quote
    )
      return false;
    const prompts = messages
      .filter(
        (m) =>
          (m.from === 'you' || m.from === 'command') && !m.reports && !m.text.startsWith('[mesa]'),
      )
      .reverse();
    const index = Math.max(
      -1,
      Math.min(prompts.length - 1, history + (e.key === 'ArrowUp' ? 1 : -1)),
    );
    e.preventDefault();
    put({ ...empty, text: prompts[index]?.text ?? '' });
    recall(index);
    return true;
  };
  const paste = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    if (raw.current) {
      raw.current = false;
      return;
    }
    const body = e.clipboardData.getData('text/plain');
    const lines = body.split('\n').length;
    if (lines < 8 && body.length < 800) return;
    e.preventDefault();
    let n = 1;
    while (draft.text.includes(`[ Paste #${n} `)) n++;
    const token = `[ Paste #${n} - ${lines} lines ]`;
    const { selectionStart: start, selectionEnd: end } = e.currentTarget;
    update({
      text: draft.text.slice(0, start) + token + draft.text.slice(end),
      pastes: [...draft.pastes, { token, body: fence(body) }],
    });
    requestAnimationFrame(() =>
      field.current?.setSelectionRange(start + token.length, start + token.length),
    );
  };
  const attach = (files: ChatAttachment[]) => {
    const current = parse(readKept(key));
    return update({
      files: [
        ...current.files,
        ...files.filter((f) => !current.files.some((c) => c.path === f.path)),
      ],
    });
  };
  const submit = () => {
    const id = draft.id ?? crypto.randomUUID();
    put({ ...draft, id });
    return {
      message: { id, text, files: draft.files },
      mentionText: prompt,
      accepted: () => {
        if (parse(readKept(key)).id === id) put(empty);
        if (parse(readKept(stashKey)).id === id) put(empty, stashKey);
        recall(-1);
      },
    };
  };
  return {
    draft,
    loading: actions?.loading,
    occupied: occupied(draft),
    stash: occupied(stash) ? stash : undefined,
    discard: () => {
      if (put(empty, stashKey)) setDiscarded(stash);
    },
    undo:
      discarded && !occupied(stash)
        ? () => {
            if (put(discarded, stashKey)) setDiscarded(undefined);
          }
        : undefined,
    forget: () => setDiscarded(undefined),
    collapsed,
    collapse,
    setText,
    update,
    keys,
    paste,
    attach,
    swap,
    submit,
    text,
    prompt,
    clear: () => put(empty),
    jump: actions?.jump,
  };
}
