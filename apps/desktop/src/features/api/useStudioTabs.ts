import { type ApiRequest, FIXED_SHORTCUTS } from '@mesa/core/browser';
import { type RefObject, useEffect, useEffectEvent, useState } from 'react';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import type { Studio } from './useStudio';
import { isDraft } from './workspaces/requestDraft';

export type TabAction = {
  label: string;
  shortcut?: string;
  disabled?: boolean;
  run: () => void;
};

/** The open requests' menu and keys, and the question before a tab with edits closes. */
export function useStudioTabs(s: Studio, strip: RefObject<HTMLElement | null>, create: () => void) {
  const [asking, ask] = useState<ApiRequest[]>();
  const dirty = (row: ApiRequest) => isDraft(row, s.savedRequests.get(row.id));
  const force = (rows: ApiRequest[]) => s.close(rows.map(({ id }) => id));
  const close = (rows: ApiRequest[]) => (rows.some(dirty) ? ask(rows) : force(rows));
  const current = s.environment ?? s.request ?? s.collection;

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const held = strip.current?.ownerDocument.activeElement;
    const studio = strip.current?.closest('[data-api-studio]');
    // A dialog and another part of the app keep their own keys.
    if (held && held !== held.ownerDocument.body && studio && !studio.contains(held)) return;
    const act = pressed(event, FIXED_SHORTCUTS.saveFile)
      ? () => current && s.saveOne(current.id)
      : pressed(event, FIXED_SHORTCUTS.newRequest)
        ? create
        : pressed(event, FIXED_SHORTCUTS.closeTab) && s.request && s.tabs.includes(s.request)
          ? () => s.request && close([s.request])
          : undefined;
    if (!act) return;
    event.preventDefault();
    event.stopPropagation();
    if (!event.repeat && !s.pending) act();
  });
  useEffect(() => {
    // Studio can be in its own window, which has its own keys.
    const view = strip.current?.ownerDocument.defaultView;
    const listen = (event: KeyboardEvent) => onKey(event);
    view?.addEventListener('keydown', listen, { capture: true });
    return () => view?.removeEventListener('keydown', listen, { capture: true });
  }, [strip]);

  const menuOf = (row: ApiRequest): TabAction[][] => {
    const others = s.tabs.filter((tab) => tab !== row);
    return [
      [
        { label: 'New request', shortcut: FIXED_SHORTCUTS.newRequest, run: create },
        { label: 'Duplicate tab', run: () => s.duplicateRequest(row) },
      ],
      [
        {
          label: 'Save',
          shortcut: FIXED_SHORTCUTS.saveFile,
          disabled: !dirty(row) || s.pending,
          run: () => s.saveOne(row.id),
        },
      ],
      [
        { label: 'Close tab', shortcut: FIXED_SHORTCUTS.closeTab, run: () => close([row]) },
        { label: 'Force close tab', run: () => force([row]) },
        { label: 'Close other tabs', disabled: !others.length, run: () => close(others) },
        { label: 'Close all tabs', run: () => close(s.tabs) },
        { label: 'Force close all tabs', run: () => force(s.tabs) },
      ],
    ];
  };
  const unsaved = asking?.filter(dirty) ?? [];
  return {
    dirty,
    close: (row: ApiRequest) => close([row]),
    menuOf,
    question: asking && {
      title:
        unsaved.length === 1
          ? `Close “${unsaved[0]?.name || 'Untitled request'}” with unsaved changes?`
          : `Close ${unsaved.length} tabs with unsaved changes?`,
      label: asking.length === 1 ? 'Close tab' : 'Close tabs',
      cancel: () => ask(undefined),
      confirm: () => {
        ask(undefined);
        force(asking);
      },
    },
  };
}
