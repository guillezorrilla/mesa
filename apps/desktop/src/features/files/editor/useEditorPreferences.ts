import type { Config } from '@mesa/core';
import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { warningOf } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';

const DEFAULT_EDITOR: Config['editor'] = {
  fontSize: 13,
  tabSize: 2,
  wordWrap: false,
  vim: false,
  external: [],
};

/** The profile's editor settings and the tree's text size, and how one editor setting is saved. */
export function useEditorPreferences() {
  const run = useRun();
  const { acting, act } = useAct();
  const config = useCommand('config.get');
  return {
    preferences: config.data?.editor ?? DEFAULT_EDITOR,
    treeFontSize: config.data?.appearance.fileTreeFontSize ?? DEFAULT_APPEARANCE.fileTreeFontSize,
    saving: acting,
    save: (path: keyof Config['editor'], value: unknown) =>
      act(async () => {
        const result = await run('config.set', { path: `editor.${path}`, value });
        if (!result) return undefined;
        await config.refresh();
        return warningOf(result);
      }),
  };
}
