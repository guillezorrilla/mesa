import type { SessionControls } from '@mesa/core';
import { Gauge, Loader2 } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { resetText } from '@/features/usage/limits/limitText';
import { PlanLimitList } from '@/features/usage/limits/PlanLimitList';
import { useNow } from '@/lib/time/useNow';
import { UsagePanel } from '../commands/UsagePanel';

/**
 * A Structured session's plan usage: Claude Code's last `/usage` report, the limits Mesa has of the
 * agent by itself (Codex, Antigravity), or, for an Antigravity not read yet, which answers `/usage`
 * with text alone, that command, whose reply is in the chat. An agent that says none of these has no button.
 */
export function UsagePopover(props: { controls: SessionControls; onCheck: () => Promise<void> }) {
  const now = useNow();
  const { agent, limits, usage, usageReport } = props.controls;
  const [checking, setChecking] = useState(false);
  const asks = agent === 'claude' || agent === 'antigravity';
  if (!asks && !limits?.length) return null;
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button variant="ghost" size="icon-sm" aria-label="Usage" className="size-7">
          <Gauge aria-hidden />
        </Button>
      </PopoverTrigger>
      <PopoverContent data-testid="usage-card" align="end" className="w-96 text-xs">
        {limits?.length ? (
          <PlanLimitList
            className="text-sm"
            limits={limits.map(({ label, usedPercent, resetsAt }) => ({
              label,
              percent: usedPercent,
              resets: resetsAt && resetText(resetsAt, now),
            }))}
          />
        ) : usageReport ? (
          <UsagePanel report={usageReport} />
        ) : (
          <p className="whitespace-pre-wrap">
            {agent === 'antigravity'
              ? 'Antigravity answers /usage in the chat.'
              : (usage ?? 'No usage read yet in this session.')}
          </p>
        )}
        {asks && !limits?.length && (
          <Button
            size="sm"
            variant="outline"
            className="mt-2"
            disabled={checking}
            onClick={() => {
              setChecking(true);
              void props.onCheck().finally(() => setChecking(false));
            }}
          >
            {checking && (
              <Loader2 aria-hidden className="animate-spin motion-reduce:animate-none" />
            )}
            Check usage
          </Button>
        )}
      </PopoverContent>
    </Popover>
  );
}
