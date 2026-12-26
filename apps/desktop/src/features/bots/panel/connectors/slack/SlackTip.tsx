import type { TreeRow } from '@mesa/core';
import { reportedState, WAITING_STATES } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useState } from 'react';
import { botsOff } from '@/features/organization/company';
import { ownSession, useNewSessions } from '@/features/sessions/useNewSessions';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { useBotsContext } from '../../../useBots';
import { SlackOfferDialog } from './SlackOfferDialog';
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
  return onboarding?.slackTip === 'pending' && !chat && !botsOff(config.data) ? (
    <Dialogs onSaved={config.refreshEverywhere} />
  ) : null;
}

function Dialogs({ onSaved }: { onSaved: () => Promise<unknown> }) {
  // Asks Slack when it is connected, so only once the offer is due.
  const slack = useCommand('slack.status');
  const bots = useBotsContext();
  const run = useRun();
  const [closed, setClosed] = useState(false);
  const [setup, setSetup] = useState(false);
  const already = slack.data?.connected && !setup;
  const dismiss = async () => {
    setClosed(true);
    await run('config.set', { path: 'onboarding.slackTip', value: 'dismissed' });
    await onSaved();
  };
  // Connected without it, it is settled once, so Slack is not asked over every session.
  const settle = useEffectEvent(() => void dismiss());
  useEffect(() => {
    if (already) settle();
  }, [already]);
  if (closed || !slack.data || already) return null;
  const first = bots?.bots?.length === 0;
  return setup ? (
    <SlackSetupDialog
      slack={slack.data}
      onConnected={async () => {
        await slack.refreshEverywhere();
        if (first) bots.openDialog({ kind: 'new' });
      }}
      // Left half way, it is offered no more: a bot's Connectors tab has it.
      onClose={() => void dismiss()}
    />
  ) : (
    <SlackOfferDialog
      first={first}
      onConnect={() => setSetup(true)}
      onDismiss={() => void dismiss()}
    />
  );
}
