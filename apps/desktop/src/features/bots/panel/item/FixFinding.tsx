import type { BotItemDetail } from '@mesa/core';
import { CodeXml } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useFixFinding } from './useFixFinding';

/** Starts a session of the person's own on an open finding, once its project is confirmed. */
export function FixFinding({ item }: { item: BotItemDetail }) {
  const [asking, setAsking] = useState(false);
  return (
    <>
      <Button size="sm" onClick={() => setAsking(true)}>
        <CodeXml aria-hidden /> Fix in session
      </Button>
      {asking && <FixDialog item={item} onClose={() => setAsking(false)} />}
    </>
  );
}

function FixDialog({ item, onClose }: { item: BotItemDetail; onClose: () => void }) {
  const fix = useFixFinding(item, onClose);
  return (
    <ActionDialog
      testId="fix-finding"
      title={`Fix finding #${item.number}`}
      description="A new session checks the finding, fixes it and tests the fix in its own worktree. The finding stays open and shows its pull request."
      error={fix.failed}
      submit={{
        label: fix.acting ? 'Starting...' : 'Start session',
        testId: 'confirm-fix-finding',
        disabled: fix.acting || !fix.project,
      }}
      onSubmit={fix.start}
      onCancel={fix.cancel}
    >
      <ProjectField
        framed
        projects={fix.projects}
        value={fix.project}
        onChange={fix.pick}
        disabled={fix.acting}
      />
      {fix.projects && (
        <Muted size="xs">
          {fix.suggested
            ? `Mesa suggests ${fix.suggested}, from the session or bot that reported this. Change it if the code is elsewhere.`
            : 'Mesa cannot tell which project this belongs to. Choose the one that holds the code.'}
        </Muted>
      )}
    </ActionDialog>
  );
}
