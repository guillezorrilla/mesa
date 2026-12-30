import { useEffect, useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { DraftTarget } from '../backend/useSessionDraft';
import { limits } from '../import/useImport';
import type { SessionDraft } from '../sessionDraft';

export type HandoffFile = Pick<DraftTarget, 'project' | 'session' | 'checkout' | 'changes'> & {
  path: string;
};

// Each Git refresh supplies a new list of changes. Reuse a preview only for the same revision.
export function useSessionHandoff({ project, session, checkout, path, changes }: HandoffFile) {
  const call = useCall();
  const known = useRef('');
  const [draft, setDraft] = useState<SessionDraft | { error: string }>();
  useEffect(() => {
    if (!changes.some((change) => change.path === path)) return;
    let current = true;
    async function read() {
      const target = { project, checkout, path };
      const file = known.current
        ? await call('files.look', { ...target, known: known.current })
        : await call('files.read', target);
      if (!current) return;
      if (!file.ok) {
        known.current = '';
        setDraft({ error: file.error.message });
        return;
      }
      if ('unchanged' in file.data && file.data.unchanged) return;
      known.current = '';
      setDraft(undefined);
      const { text } = file.data;
      if (new Blob([text]).size > limits.perFileMiB * 1024 * 1024) {
        setDraft({ error: 'Too large to preview' });
        return;
      }
      const preview = await call('api.import', text);
      if (!current) return;
      known.current = file.data.revision;
      if (!preview.ok) {
        setDraft({ error: preview.error.message });
        return;
      }
      if (!preview.data.handoff) {
        setDraft({ error: 'Expected a workspace handoff' });
        return;
      }
      setDraft({
        file: path,
        fileRevision: file.data.revision,
        project,
        checkout,
        session,
        data: preview.data,
      });
    }
    void read();
    return () => {
      current = false;
    };
  }, [call, project, session, checkout, path, changes]);
  return draft;
}
