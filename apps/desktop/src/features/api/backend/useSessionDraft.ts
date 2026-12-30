import type { GitChange } from '@mesa/core';
import type { ApiDraft } from '@mesa/core/browser';
import { type RefObject, useEffect, useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { useProfileKept } from '@/lib/profileKept';

export type DraftTarget = {
  draftOwners: RefObject<Map<string, ApiDraft['owners']>>;
  session: string;
  project: string;
  checkout?: string;
  changes: GitChange[];
  branch?: string;
};

// Each successful branch look supplies fresh changes, even for a second edit of the same file.
export function useSessionDraft(
  { project, checkout, session, branch, changes, draftOwners }: DraftTarget,
  machine?: string,
) {
  const call = useCall();
  const target = JSON.stringify([machine, project, checkout]);
  const known = useRef<string | undefined>(undefined);
  const [result, setResult] = useState<ApiDraft | { error: string }>();
  // Leaving the session, or Mesa, keeps the choice.
  const [paused, pause, ready] = useProfileKept<boolean>(
    'api',
    `paused.${JSON.stringify([machine, project, checkout, session])}`,
    false,
  );
  useEffect(() => {
    if (paused || !ready) return;
    let current = true;
    async function read() {
      const reply = await call('api.draft', {
        project,
        checkout,
        branch,
        changes,
        known: known.current,
        owners: draftOwners.current.get(target),
      });
      if (!current) return;
      if (!reply.ok) {
        known.current = undefined;
        setResult({ error: reply.error.message });
      } else if (!('unchanged' in reply.data)) {
        known.current = reply.data.revision;
        setResult(reply.data);
      }
    }
    void read();
    return () => {
      current = false;
    };
  }, [call, project, checkout, branch, changes, paused, ready, draftOwners, target]);
  function rememberOwners(owners: ApiDraft['owners']) {
    draftOwners.current.set(target, owners);
  }
  function remember(owners: ApiDraft['owners']) {
    // A scan can omit unreadable files. Only an accepted review supplies a complete inventory.
    rememberOwners({ ...draftOwners.current.get(target), ...owners });
    return rememberOwners;
  }
  return { result, paused, pause, remember };
}
