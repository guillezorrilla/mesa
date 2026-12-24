import { useCallback } from 'react';
import { useToast } from '@/components/status/Toast';
import { useRun } from '@/lib/calls/useCommand';
import type { FileTarget } from './tabs/tab';

/** Where to open a file instead of where the setting says: in one place, or in the other one. */
export type OpenWay = { in?: 'mesa' | 'external'; other?: boolean };

/** Shift Cmd click opens the other way, once. */
export const wayOf = (event: { metaKey: boolean; shiftKey: boolean }): OpenWay =>
  event.metaKey && event.shiftKey ? { other: true } : {};

/**
 * Opens a file where core says (`mesa files open`, the setting `editor.openIn`): the person's own
 * editor, or `here`. An editor that does not start leaves the file to `here`, saying why.
 */
export function useOpenFile() {
  const run = useRun();
  const toast = useToast();
  return useCallback(
    async (
      project: string,
      target: FileTarget,
      way: OpenWay,
      here: (target: FileTarget) => void,
    ) => {
      const opened = await run('files.open', { project, ...target, ...way });
      if (!opened) return;
      if (opened.error) toast(`${opened.error}. ${target.path} opened in Mesa.`);
      if (opened.in === 'mesa') here(target);
    },
    [run, toast],
  );
}
