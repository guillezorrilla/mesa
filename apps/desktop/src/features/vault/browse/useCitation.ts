import { useState, useTransition } from 'react';
import { useCall, useCommandWhen } from '@/lib/calls/useCommand';

export function useCitation(project: string, path: string, refresh: () => Promise<void>) {
  const [version, setVersion] = useState<string>();
  const [snapshot, setSnapshot] = useState('');
  const [selected, select] = useState<{ paragraph: number; fingerprint: string }>();
  const [error, setError] = useState<string>();
  const [busy, start] = useTransition();
  const call = useCall();
  const list = useCommandWhen(!!version, 'imports.list', { project });
  const read = useCommandWhen(!!version && !!snapshot, 'vault.read', { path: snapshot });
  const passages =
    read.data?.path === snapshot && read.data.project === project ? read.data.passages : undefined;
  const fingerprint = read.data?.fingerprint;
  const paragraph = selected && selected.fingerprint === fingerprint ? selected.paragraph : 0;
  function choose(value: string) {
    setSnapshot(value);
    select(undefined);
    setError(undefined);
  }
  function close() {
    setVersion(undefined);
    choose('');
  }
  function save() {
    if (!version || !fingerprint || !passages?.[paragraph - 1]) return;
    start(async () => {
      const result = await call('vault.cite', { path, snapshot, paragraph, fingerprint, version });
      if (!result.ok) {
        setError(result.error.message);
        return;
      }
      close();
      await refresh();
    });
  }
  return {
    open: !!version,
    show: setVersion,
    close,
    choose,
    save,
    snapshot,
    paragraph,
    setParagraph: (paragraph: number) => {
      if (fingerprint) select({ paragraph, fingerprint });
    },
    passages,
    busy,
    items: list.data?.items,
    error: error ?? list.error?.message ?? read.error?.message,
  };
}
