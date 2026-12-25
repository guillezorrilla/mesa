import type { TreeRow } from '@mesa/core';
import { checkText, sessionFolder } from '@mesa/core/browser';
import { Copy } from 'lucide-react';
import { useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useRun } from '@/lib/calls/useCommand';

/**
 * Runs a session's project check in its folder (`mesa check`): a pass is one line; a failure
 * shows its first errors and copies the log's path, as the app opens no file outside a checkout.
 */
export function useRunCheck() {
  const run = useRun();
  const toast = useToast();
  const { clipboard } = usePlatform();
  const [checking, setChecking] = useState(false);
  const check = async (row: TreeRow & { project: string }) => {
    const folder = sessionFolder(row);
    setChecking(true);
    const result = await run('projects.check', {
      project: row.project,
      ...(folder ? { checkout: folder } : {}),
    });
    setChecking(false);
    if (!result) return;
    if (result.ok) return toast(checkText(result), 'confirmation');
    const [first, ...errors] = checkText(result).split('\n');
    toast([first, ...errors.slice(0, 3)].join('\n'), 'alert', {
      label: 'Copy log path',
      icon: Copy,
      onFollow: () => void clipboard.write(result.log),
    });
  };
  return { check, checking };
}
