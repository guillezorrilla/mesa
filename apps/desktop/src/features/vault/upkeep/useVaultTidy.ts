import type { Result, VaultMoved, VaultTidy } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Recorded } from '@/lib/client/spec';
import { useToggleSet } from '@/lib/useToggleSet';
import { useSourceReviews } from './useSourceReviews';

/**
 * The notes `mesa vault tidy` proposes, the ones picked, and the moves: `archive` the picked and
 * `undo` the last archive. `onMoved` lists the vault again once notes moved.
 */
export function useVaultTidy(project: string, cited: boolean, onMoved: () => Promise<void>) {
  const call = useCall();
  const [found, setList] = useState<{ project: string; list: VaultTidy }>();
  const list = found?.project === project ? found.list : undefined;
  const { reviews, pin, adopt } = useSourceReviews(project, 0, cited, list);
  const [picked, toggle, setPicked] = useToggleSet();
  const [last, setArchived] = useState<{ project: string; notes: VaultMoved['notes'] }>();
  const archived = last?.project === project ? last.notes : [];
  const [message, setSaid] = useState<{
    project: string;
    text: string;
    failed?: boolean;
    receipt?: string;
  }>();
  const [busy, setBusy] = useState(false);
  const active = useRef(true);
  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
    };
  }, []);
  const look = async () => {
    const result = await call('vault.tidy', { project });
    if (!active.current) return;
    setPicked(new Set());
    if (result.ok) adopt(result.data);
    setList(result.ok ? { project, list: result.data } : undefined);
    if (!result.ok) setSaid({ project, text: result.error.message, failed: true });
  };
  const act = async (work: () => Promise<void>) => {
    setBusy(true);
    setSaid(undefined);
    await work();
    if (active.current) setBusy(false);
  };
  const move = (run: () => Promise<Result<Recorded<VaultMoved>>>, back: boolean) =>
    act(async () => {
      const result = await run();
      if (!active.current) return;
      if (!result.ok) {
        setSaid({ project, text: result.error.message, failed: true });
        return;
      }
      const moved = result.data.notes;
      setArchived(back ? undefined : { project, notes: moved });
      setSaid({
        project,
        text: `${back ? 'Put back' : 'Archived'} ${counted(moved.length, 'note')}.`,
      });
      await Promise.all([look(), onMoved()]);
    });
  const chosen = list?.items.filter((item) => picked.has(item.path)) ?? [];
  const archive = () =>
    move(
      () => call('vault.archive', { notes: chosen.map((item) => `${item.path}@${item.hash}`) }),
      false,
    );
  const undo = () =>
    move(() => call('vault.restore', { notes: archived.map((note) => note.to) }), true);
  return {
    list,
    reviews,
    pin,
    reviewed: (receipt?: string) =>
      act(async () => {
        setSaid({ project, text: 'Review recorded.', receipt });
        await Promise.all([look(), onMoved()]);
      }),
    picked,
    toggle,
    chosen,
    archived,
    said: message?.project === project ? message : undefined,
    busy,
    look: () => act(look),
    archive,
    undo,
  };
}
