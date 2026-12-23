import { Square } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ActionDialog } from '@/components/layout/ActionDialog';

/** A worker's Stop, from its Crew card or its card in the chat: it asks first, then `onStop`. */
export function StopWorkerButton(props: { title: string; disabled: boolean; onStop: () => void }) {
  const [asking, setAsking] = useState(false);
  return (
    <>
      <IconButton
        label={`Stop ${props.title}`}
        icon={Square}
        size="icon-xs"
        disabled={props.disabled}
        onClick={() => setAsking(true)}
      />
      {asking && (
        <ActionDialog
          testId="crew-stop-dialog"
          title={`Stop ${props.title}?`}
          description="Its agent ends now. Its worktree, branch and reports stay."
          submit={{
            label: 'Stop',
            testId: 'crew-stop-confirm',
            disabled: false,
            variant: 'destructive',
          }}
          onSubmit={() => {
            props.onStop();
            setAsking(false);
          }}
          onCancel={() => setAsking(false)}
        />
      )}
    </>
  );
}
