import type { ApiDraft, ApiImport } from '@mesa/core/browser';
import { createContext } from 'react';
import { copyDefinitions } from './workspaces/duplicateWorkspace';

export type SessionDraft = {
  checkout?: string;
  file: string;
  fileRevision?: string;
  project: string;
  session: string;
  data: ApiImport;
  backend?: ApiDraft;
  rememberOwners?: (owners: ApiDraft['owners']) => void;
};

// Keep API definitions out of the navigation history and scoped to the current machine.
export const OpenSessionDraft = createContext<((draft: SessionDraft) => void) | undefined>(
  undefined,
);

// The Git panel can reopen a cached preview. Each copy needs independent request tabs.
export function copyDraft(draft: SessionDraft): SessionDraft {
  return { ...draft, data: copyDefinitions(draft.data) };
}
