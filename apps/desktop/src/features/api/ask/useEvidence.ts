import { GENERAL_PROJECT } from '@mesa/core/browser';
import { useToast } from '@/components/status/Toast';
import { useOpenFile } from '@/features/files/useOpenFile';
import { useCall } from '@/lib/calls/useCommand';
import type { Conversation } from './threads';

export type OpenEvidence = (
  project: string,
  file: { checkout?: string; path: string; line?: number },
) => void;

/** Opens a file an answer cites, at its line, from the checkout the session ran in. */
export function useEvidence({ session, project, checkout }: Conversation, onFile: OpenEvidence) {
  const call = useCall();
  const toast = useToast();
  const openFile = useOpenFile();
  return async (target: string) => {
    const found = await call('files.link', { session, target });
    if (!found.ok || project === GENERAL_PROJECT) {
      toast(found.ok ? 'This file is in no project.' : found.error.message);
      return;
    }
    const { path, line } = found.data;
    await openFile(project, { path, line, checkout }, {}, (file) => onFile(project, file));
  };
}
