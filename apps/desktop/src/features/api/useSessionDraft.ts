import type { GitChange } from '@mesa/core';
import type { ApiDraft } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';

export type DraftTarget = {
  session: string;
  project: string;
  checkout?: string;
  changes: GitChange[];
  branch?: string;
};

// Each successful branch look supplies fresh changes, even for a second edit of the same file.
export function useSessionDraft({ project, checkout, branch, changes }: DraftTarget) {
  const call = useCall();
  const known = useRef<string | undefined>(undefined);
  const [result, setResult] = useState<ApiDraft | { error: string }>();
  const [paused, pause] = useState(false);
  useEffect(() => {
    if (paused) return;
    let current = true;
    async function read() {
      const reply = await call('api.draft', {
        project,
        checkout,
        branch,
        changes,
        known: known.current,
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
  }, [call, project, checkout, branch, changes, paused]);
  return { result, paused, pause };
}
