import type { SlashCommand } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { useMenuKeys } from '../chat/composer/useMenuKeys';
import { completion, slashGroups, slashQuery } from './slashMatches';

/**
 * The slash menu's state for a composer holding `text` in session `session`: the groups to show
 * (none while closed), the highlighted command, and a key handler for the textarea that moves,
 * completes (Enter or Tab) or closes (Esc). `setText` receives the completed text.
 */
export function useSlashMenu(session: string, text: string, setText: (text: string) => void) {
  const call = useCall();
  const [loaded, setLoaded] = useState<{ session: string; list: SlashCommand[] }>();
  // Another session's list is never shown for this one while its own loads.
  const commands = loaded?.session === session ? loaded.list : [];
  const skill = text.match(/(?:^|\s)\$([^\s$]*)$/);
  const query = skill?.[1] ?? slashQuery(text);
  const wanted = query !== undefined;
  useEffect(() => {
    if (!wanted) return;
    let live = true;
    void call('commands.list', { target: session }).then((r) => {
      if (live && r.ok) setLoaded({ session, list: r.data });
    });
    return () => {
      live = false;
    };
  }, [wanted, session, call]);
  const groups =
    query === undefined
      ? []
      : slashGroups(skill ? commands.filter((c) => c.source === 'skill') : commands, query);
  const complete = (c: SlashCommand) =>
    skill
      ? `${text.slice(0, -(skill[1] ?? '').length - 1)}${completion(c).trimEnd()} `
      : completion(c);
  const { open, ...keys } = useMenuKeys({
    items: groups.flatMap((g) => g.items),
    query,
    text,
    completed: (command) => complete(command) === text,
    pick: (command) => {
      setText(complete(command));
      return complete(command);
    },
  });
  return { groups: open ? groups : [], ...keys };
}
