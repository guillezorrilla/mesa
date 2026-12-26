import type { AgentLimits } from '@mesa/core';
import { RotateCcw } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { ResetDialog } from './ResetDialog';
import { availableText, hitWindow, OUTCOME_TITLES } from './resetCredits';

/**
 * A Codex row's reset credits (#1355, B, orca's Use reset): shown only while a limit a credit can
 * refill is hit and a credit exists; Use reset confirms, spends one (`mesa usage reset codex`),
 * says the outcome in a toast, and reads the limits again.
 */
export function ResetCallout(props: { agent: AgentLimits; onChanged: () => void }) {
  const now = useNow();
  const [confirming, setConfirming] = useState(false);
  const { acting, act } = useAct();
  const run = useRun();
  const credits = props.agent.resetCredits;
  const hit = hitWindow(props.agent);
  if (!credits?.available || !hit) return null;
  const use = () =>
    act(async () => {
      const done = await run('usage.reset');
      setConfirming(false);
      props.onChanged();
      return (
        done && { text: `${OUTCOME_TITLES[done.outcome]}. ${done.words}`, tone: 'confirmation' }
      );
    });
  return (
    <div
      data-testid="reset-callout"
      className="flex items-center gap-2.5 rounded-md border border-state-waiting/40 bg-state-waiting/10 px-3 py-2"
    >
      <RotateCcw aria-hidden className="size-4 shrink-0 text-state-waiting" />
      <div className="min-w-0 flex-1 text-xs">
        <p className="font-medium">{hit.window} limit hit</p>
        <p className="text-muted-foreground">{availableText(credits, now)}</p>
      </div>
      <Button size="sm" className="h-7 text-xs" onClick={() => setConfirming(true)}>
        Use reset
      </Button>
      {confirming && (
        <ResetDialog
          limit={hit}
          available={credits.available}
          busy={acting}
          onUse={() => void use()}
          onCancel={() => setConfirming(false)}
        />
      )}
    </div>
  );
}
