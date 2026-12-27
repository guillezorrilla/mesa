import { useState, useTransition } from 'react';
import { useCall, useCommandWhen } from '@/lib/calls/useCommand';

export function useCitation(project: string, path: string, refresh: () => Promise<void>) {
  const [open, setOpen] = useState(false);
  const [snapshot, setSnapshot] = useState('');
  const [paragraph, setParagraph] = useState(0);
  const [error, setError] = useState<string>();
  const [busy, start] = useTransition();
  const call = useCall();
  const list = useCommandWhen(open, 'imports.list', { project });
  const read = useCommandWhen(open && !!snapshot, 'vault.read', { path: snapshot });
  const passages =
    read.data?.path === snapshot && read.data.project === project ? read.data.passages : undefined;
  function choose(value: string) {
    setSnapshot(value);
    setParagraph(0);
    setError(undefined);
  }
  function close() {
    setOpen(false);
    choose('');
  }
  function save() {
    const fingerprint = read.data?.fingerprint;
    if (!fingerprint || !passages?.[paragraph - 1]) return;
    start(async () => {
      const result = await call('vault.cite', { path, snapshot, paragraph, fingerprint });
      if (!result.ok) {
        setError(result.error.message);
        return;
      }
      close();
      await refresh();
    });
  }
  return {
    open,
    show: () => setOpen(true),
    close,
    choose,
    save,
    snapshot,
    paragraph,
    setParagraph,
    passages,
    busy,
    items: list.data?.items,
    error: error ?? list.error?.message ?? read.error?.message,
  };
}
