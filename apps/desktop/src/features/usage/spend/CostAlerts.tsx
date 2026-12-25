import type { Config, UsageReport } from '@mesa/core';
import { money } from '@mesa/core/browser';
import { BellRing } from 'lucide-react';
import { useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { COST_ALERTS, useCostAlertDraft } from './useCostAlertDraft';

/**
 * Informational spend thresholds: each shows progress toward it, and all save together. With none
 * set, the section is one row until it is opened.
 */
export function CostAlerts(props: {
  usage: Config['usage'];
  report: UsageReport;
  onSaved: () => Promise<void>;
}) {
  const toast = useToast();
  const [open, setOpen] = useState(() => COST_ALERTS.some(([key]) => props.usage[key] > 0));
  const { draft, edit, amount, valid, canSave, save } = useCostAlertDraft(
    props.usage,
    props.onSaved,
  );
  if (!open)
    return (
      <section
        className="flex items-center justify-between rounded-lg border bg-background px-4 py-2"
        aria-label="Cost alerts"
      >
        <h3 className="flex items-center gap-2 text-sm font-medium">
          <BellRing aria-hidden className="size-4 text-muted-foreground" /> Cost alerts
          <span className="text-xs font-normal text-muted-foreground">Off</span>
        </h3>
        <Button size="sm" variant="ghost" className="h-7 text-xs" onClick={() => setOpen(true)}>
          Set up
        </Button>
      </section>
    );
  return (
    <section className="space-y-4 rounded-lg border bg-background p-4" aria-label="Cost alerts">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h3 className="flex items-center gap-2 text-sm font-medium">
            <BellRing aria-hidden className="size-4 text-state-waiting" /> Cost alerts
          </h3>
          <Muted size="xs" className="mt-1">
            Informational only: alerts never pause sessions. Days and months count in local time.
          </Muted>
        </div>
        <Button
          size="sm"
          variant="ghost"
          className="h-7 text-xs"
          onClick={() =>
            toast(
              `Preview: known estimated daily cost reached your ${money(amount('dailyAlertUsd') || 10)} alert. Agents keep running.`,
              'alert',
            )
          }
        >
          Preview alert
        </Button>
      </div>
      <div className="grid divide-y md:grid-cols-3 md:divide-x md:divide-y-0">
        {COST_ALERTS.map(([key, label, period]) => {
          const limit = props.usage[key];
          const spent = props.report.periods[period].estimatedCostUsd;
          const reached = props.report.alerts.some((alert) => alert.period === period);
          return (
            <div key={key} className="space-y-2 py-3 md:px-4 md:py-0 md:first:pl-0 md:last:pr-0">
              <label htmlFor={`usage-${key}`} className="text-xs font-medium text-muted-foreground">
                {label}
              </label>
              <div className="flex items-center rounded-md border border-input bg-card px-2 focus-within:ring-1 focus-within:ring-ring">
                <span className="text-xs text-muted-foreground">$</span>
                <input
                  id={`usage-${key}`}
                  type="number"
                  min="0"
                  step="0.01"
                  inputMode="decimal"
                  placeholder="Off"
                  aria-invalid={!valid(key)}
                  className="w-full [appearance:textfield] bg-transparent px-1.5 py-1 text-sm outline-none placeholder:text-muted-foreground [&::-webkit-inner-spin-button]:appearance-none"
                  value={draft[key]}
                  onChange={(event) => edit(key, event.target.value)}
                />
              </div>
              {limit > 0 ? (
                <>
                  <div className="h-1 overflow-hidden rounded-full bg-accent">
                    <div
                      className={reached ? 'h-full bg-state-waiting' : 'h-full bg-state-working'}
                      style={{ width: `${Math.min(100, ((spent ?? 0) / limit) * 100)}%` }}
                    />
                  </div>
                  <p
                    className={`text-[11px] ${reached ? 'text-state-waiting' : 'text-muted-foreground'}`}
                  >
                    {reached ? 'Reached: ' : ''}
                    {money(spent)} of {money(limit)}
                  </p>
                </>
              ) : (
                <p className="text-[11px] text-muted-foreground">No alert configured</p>
              )}
            </div>
          );
        })}
      </div>
      <div className="flex justify-end">
        <Button
          size="sm"
          variant="secondary"
          className="h-7 shrink-0 text-xs"
          disabled={!canSave}
          onClick={() => void save()}
        >
          Save
        </Button>
      </div>
    </section>
  );
}
