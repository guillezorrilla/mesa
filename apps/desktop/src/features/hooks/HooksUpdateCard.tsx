import { HOOKS_UPDATE_DETAIL } from '@mesa/core/browser';
import { RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { WorkspaceCard } from '@/components/layout/WorkspaceCard';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import { HooksUpdateDialog } from './HooksUpdateDialog';

export function HooksUpdateCard() {
  const hooks = useCommand('hooks.status');
  const [closed, setClosed] = useState(false);
  const [open, setOpen] = useState(false);
  if (open) return <HooksUpdateDialog onClose={() => setOpen(false)} />;
  if (closed || !hooks.data?.needsUpdate) return null;
  return (
    <WorkspaceCard
      testId="hooks-update-card"
      label="Notice"
      icon={RefreshCw}
      title="Mesa's session hooks need an update"
      line={HOOKS_UPDATE_DETAIL}
      action={
        <Button size="sm" variant="secondary" onClick={() => setOpen(true)}>
          Update hooks
        </Button>
      }
      closeLabel="Close notice"
      onClose={() => setClosed(true)}
    />
  );
}
