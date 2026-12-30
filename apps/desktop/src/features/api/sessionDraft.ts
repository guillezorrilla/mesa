import type { ApiImport } from '@mesa/core/browser';
import { createContext } from 'react';

export type SessionDraft = {
  checkout?: string;
  file: string;
  project: string;
  session: string;
  data: ApiImport;
};

// Keep API definitions out of the navigation history and scoped to the current machine.
export const OpenSessionDraft = createContext<((draft: SessionDraft) => void) | undefined>(
  undefined,
);

// The Git panel can reopen a cached preview. Each copy needs independent request tabs.
export function copyDraft(draft: SessionDraft): SessionDraft {
  const data = structuredClone(draft.data);
  for (const collection of data.collections) {
    collection.id = crypto.randomUUID();
    for (const request of collection.requests) request.id = crypto.randomUUID();
  }
  for (const environment of data.environments) environment.id = crypto.randomUUID();
  return { ...draft, data };
}
