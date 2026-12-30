import { useState } from 'react';
import { useToast } from '@/components/status/Toast';
import type { SharedRequest } from '@/features/api/ImportDialog';
import type { ProjectAddRequest } from '@/features/projects/add/AddProjectMenu';
import { usePlace } from '@/lib/place/usePlace';

/** Which dialogs that bring something in are open, and with what (WorkspaceDialogs draws them). */
export function useWorkspaceDialogs() {
  const toast = useToast();
  const [cloneLink, setCloneLink] = useState<{ url: string; request: number }>();
  const { machine } = usePlace();
  // Keep only the template once the recipient chooses to review it in Studio.
  const [share, setShare] = useState<string | SharedRequest>();
  const closeShare = () => setShare(undefined);
  /** The company library a link invites to. */
  const [invitation, setInvitation] = useState<string>();
  const [projectAdd, setProjectAdd] = useState<ProjectAddRequest>();
  return {
    cloneLink,
    shareLink: typeof share === 'string' ? share : undefined,
    sharedRequest: typeof share === 'object' ? share : undefined,
    reviewRequest:
      machine !== undefined ? undefined : (json: string) => setShare({ json, close: closeShare }),
    invitation,
    projectAdd,
    openClone: (url: string) =>
      setCloneLink((last) => ({ url, request: (last?.request ?? 0) + 1 })),
    closeClone: () => setCloneLink(undefined),
    startFromShare: () => setShare((open) => open ?? ''),
    // One share at a time: a web page must not swap the share under the person's click.
    openShare: (link: string) => {
      if (share === undefined) setShare((open) => open ?? link);
      else toast('Close the share that is open, then open the link again.');
    },
    closeShare,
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
