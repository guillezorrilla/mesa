import type { SlashCommand } from '@mesa/core';
import { useEffect } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';
import { useResetState } from '@/lib/useResetState';
import { useMenuKeys } from '../chat/composer/useMenuKeys';
import { completion, slashGroups, slashQuery } from './slashMatches';

/**
 * The slash menu's state for a composer holding `text` in session `session`: the groups to show
 * (none while closed), the highlighted command, and a key handler for the textarea that moves,
 * completes (Enter or Tab) or closes (Esc). `setText` receives the completed text.
 */
export function useSlashMenu(
  session: string,
  text: string,
  setText: (text: string) => void,
  context?: string,
) {
  const call = useCall();
  const { machine, reads } = usePlace();
  const skill = text.match(/(?:^|\s)\$([^\s$]*)$/);
  const query = skill?.[1] ?? slashQuery(text);
  const scope =
    query === undefined ? undefined : JSON.stringify([session, context, machine, reads]);
  const [closed, close] = useResetState<string | undefined>(undefined, scope);
  const wanted = scope && closed !== text ? scope : undefined;
  const [commands, setCommands] = useResetState<SlashCommand[]>([], wanted);
  useEffect(() => {
    if (!wanted) return;
    let live = true;
    void call('commands.list', { target: session }).then((r) => {
      if (live && r.ok) setCommands(r.data);
    });
    return () => {
      live = false;
    };
  }, [wanted, session, call, setCommands]);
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
    query: commands.length ? query : undefined,
    onDismiss: close,
    text,
    completed: (command) => !command.terminalOnly && complete(command) === text,
    pick: (command) => {
      if (command.terminalOnly) return text;
      const next = complete(command);
      setText(next);
      return next;
    },
  });
  return { groups: open ? groups : [], ...keys };
}
