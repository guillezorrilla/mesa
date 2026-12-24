import type { CopyFormat, ErrorGroup, ServerLogEntry } from '@mesa/core';
import { copyText, groupSummaryText } from '@mesa/core/browser';
import { useCallback } from 'react';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';

/**
 * Copies log entries to the person's pasteboard as `copyText` writes them, or a group as its
 * summary, or any text (`put`, with what it is), and says so in a toast; `source` names where they
 * came from. Stable callbacks.
 */
export function useCopy(source: string) {
  const toast = useToast();
  const { clipboard } = usePlatform();
  const put = useCallback(
    (text: string, what: string) => {
      void clipboard.write(text).then(() => toast(`Copied ${what}`, 'confirmation'));
    },
    [clipboard, toast],
  );
  const copy = useCallback(
    (entries: readonly ServerLogEntry[], format: CopyFormat) =>
      put(
        copyText(entries, format, { source }),
        entries.length === 1 ? 'the line' : `${entries.length} lines`,
      ),
    [put, source],
  );
  const copyGroup = useCallback(
    (group: ErrorGroup<ServerLogEntry>) => put(groupSummaryText(group, { source }), 'the summary'),
    [put, source],
  );
  return { copy, copyGroup, put };
}
