import { useState } from 'react';
import { useToast } from '@/components/status/Toast';
import type { ProjectAddRequest } from '@/features/projects/add/AddProjectMenu';

/** Which dialogs that bring something in are open, and with what (WorkspaceDialogs draws them). */
export function useWorkspaceDialogs() {
  const toast = useToast();
  const [cloneLink, setCloneLink] = useState<{ url: string; request: number }>();
  /** The share a new session starts from: its link, empty until pasted. */
  const [shareLink, setShareLink] = useState<string>();
  /** The company library a link invites to. */
  const [invitation, setInvitation] = useState<string>();
  const [projectAdd, setProjectAdd] = useState<ProjectAddRequest>();
  return {
    cloneLink,
    shareLink,
    invitation,
    projectAdd,
    openClone: (url: string) =>
      setCloneLink((last) => ({ url, request: (last?.request ?? 0) + 1 })),
    closeClone: () => setCloneLink(undefined),
    startFromShare: () => setShareLink(''),
    // One share at a time: a web page must not swap the share under the person's click.
    openShare: (link: string) => {
      if (shareLink === undefined) setShareLink((open) => open ?? link);
      else toast('Close the share that is open, then open the link again.');
    },
    closeShare: () => setShareLink(undefined),
    openInvitation: (link: string) => {
      if (invitation === undefined) setInvitation((open) => open ?? link);
      else toast('Close the invitation that is open, then open the link again.');
    },
    closeInvitation: () => setInvitation(undefined),
    addProject: setProjectAdd,
    closeProjectAdd: () => setProjectAdd(undefined),
  };
}

export type WorkspaceDialogsState = ReturnType<typeof useWorkspaceDialogs>;
