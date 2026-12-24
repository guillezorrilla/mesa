import type { Config } from '@mesa/core';
import { DEFAULT_TERMINAL_PREFERENCES } from '@mesa/core/browser';
import { useMemo } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';

const DEFAULT: Config['editor'] = {
  openIn: 'mesa',
  autosave: true,
  fontSize: 13,
  tabSize: 2,
  wordWrap: true,
  markdown: 'rendered',
  vim: false,
  external: [],
};

/** The profile's editor settings, its font the terminal's unless it has its own, and their setter. */
export function useEditorSettings() {
  const { data, refresh } = useCommand('config.get');
  const run = useRun();
  const { act, acting } = useAct();
  const editor = data?.editor ?? DEFAULT;
  const terminal = data?.terminal.fontFamily ?? DEFAULT_TERMINAL_PREFERENCES.fontFamily;
  const settings = useMemo(
    () => ({ ...editor, fontFamily: editor.fontFamily ?? terminal }),
    [editor, terminal],
  );
  const save = <K extends keyof Config['editor']>(key: K, value: Config['editor'][K]) =>
    act(async () => {
      const result = await run('config.set', { path: `editor.${key}`, value });
      if (!result) return undefined;
      await refresh();
      return warningOf(result);
    });
  return { settings, save, saving: acting };
}

export type EditorSettings = ReturnType<typeof useEditorSettings>['settings'];
