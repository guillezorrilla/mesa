import type { TreeRow } from '@mesa/core';
import { reportedState, WAITING_STATES } from '@mesa/core/browser';
import { MessageSquareShare } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { WorkspaceCard } from '@/components/WorkspaceCard';
import { ownSession, useNewSessions } from '@/features/sessions/useNewSessions';
import { useCommand, useRun } from '@/lib/useCommand';
import { useBotsContext } from '../../../useBots';
import { SlackSetupDialog } from './SlackSetupDialog';

/** How many new sessions a person opens before Slack is offered: well after Chat is. */
const AFTER = 15;

/** Offers once, over the fifteenth new session, to ask bots from Slack: what it adds, and its setup. */
export function SlackTip({ row }: { row: TreeRow | undefined }) {
  const due = useNewSessions('mesa.slackTip', AFTER, row);
  // Not over a prompt that waits for an answer.
  return row && ownSession(row) && due && !WAITING_STATES.has(reportedState(row)) ? (
    <Offer />
  ) : null;
}

function Offer() {
  const config = useCommand('config.get');
  const { onboarding, terminal } = config.data ?? {};
  // One tip at a time: Chat's comes first.
  const chat = onboarding?.chatTip === 'pending' && terminal?.sessionView === 'terminal';
  return onboarding?.slackTip === 'pending' && !chat ? (
    <Card onSaved={config.refreshEverywhere} />
  ) : null;
}

function Card({ onSaved }: { onSaved: () => Promise<unknown> }) {
  // Asks Slack when it is connected, so only once the card is due.
  const slack = useCommand('slack.status');
  const bots = useBotsContext();
  const run = useRun();
  const [closed, setClosed] = useState(false);
  const [setup, setSetup] = useState(false);
  if (closed || !slack.data || (slack.data.connected && !setup)) return null;
  const first = bots?.bots?.length === 0;
  const dismiss = async () => {
    setClosed(true);
    await run('config.set', { path: 'onboarding.slackTip', value: 'dismissed' });
    await onSaved();
  };
  return (
    <div className="p-2">
      <WorkspaceCard
        testId="slack-tip"
        label="Tip"
        icon={MessageSquareShare}
        title="Ask your bots from Slack"
        line={`Write to a bot from your phone or a team channel. It works here on your Mac, with your projects, and answers in the thread. Only you can ask, until you add people.${first ? ' Connect Slack, then make your first bot.' : ''}`}
        action={
          <Button size="sm" variant="secondary" onClick={() => setSetup(true)}>
            Connect Slack
          </Button>
        }
        closeLabel="Close tip"
        onClose={() => void dismiss()}
      />
      {setup && (
        <SlackSetupDialog
          slack={slack.data}
          onConnected={async () => {
            await slack.refreshEverywhere();
            await dismiss();
            if (first) bots.openDialog({ kind: 'new' });
          }}
          onClose={() => setSetup(false)}
        />
      )}
    </div>
  );
}
