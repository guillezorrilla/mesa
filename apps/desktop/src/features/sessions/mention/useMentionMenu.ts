import { type RefObject, useEffect, useMemo, useState } from 'react';
import { flushSync } from 'react-dom';
import { useBotsContext } from '@/features/bots/useBots';
import { useCall } from '@/lib/calls/useCommand';
import { useMenuKeys } from '../chat/composer/useMenuKeys';
import { complete, mentionQuery } from './mentions';

/** Where the files a message can name are: the session's project, in its own checkout. */
export type MentionFiles = { project: string; checkout?: string };
/** What the menu offers: a bot, with its avatar, or a file. */
export type Mention = { name: string; avatar?: string };

const FILES = 12;
const TYPING_MS = 150;
const none: string[] = [];

/**
 * The `@` menu's state for a composer holding `text` with its caret at `caret`: the bots, and
 * from the first letter the files of its project, that match what is typed after the `@`.
 */
export function useMentionMenu(
  text: string,
  caret: number,
  setText: (text: string, caret: number) => void,
  field: RefObject<HTMLTextAreaElement | null>,
  files?: MentionFiles,
) {
  const call = useCall();
  const bots = useBotsContext()?.bots;
  const query = mentionQuery(text, caret)?.toLowerCase();
  const { project, checkout } = files ?? {};
  const [found, setFound] = useState<string[]>(none);
  useEffect(() => {
    if (!query || !project) return setFound(none);
    let live = true;
    const timer = setTimeout(async () => {
      const hits = await call('files.find', { project, checkout, query, skipIgnored: true });
      if (live) setFound(hits.ok ? hits.data.hits.slice(0, FILES).map(({ path }) => path) : none);
    }, TYPING_MS);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [query, project, checkout, call]);
  const groups = useMemo(() => {
    const named = (bots ?? []).filter(({ name }) => name.includes(query ?? ''));
    return [
      { label: 'Bots', items: named.map(({ name, avatar }): Mention => ({ name, avatar })) },
      { label: 'Files', items: found.map((name): Mention => ({ name })) },
    ].filter(({ items }) => items.length);
  }, [bots, found, query]);
  const { open, ...keys } = useMenuKeys({
    items: groups.flatMap(({ items }) => items),
    query,
    text,
    pick: ({ name }) => {
      const next = complete(text, caret, name);
      // The field's own caret goes to its end when its text is set, and the next key may be down
      // already: both are done before this returns.
      flushSync(() => setText(next.text, next.caret));
      field.current?.setSelectionRange(next.caret, next.caret);
      return next.text;
    },
  });
  return { groups: open ? groups : [], ...keys };
}
