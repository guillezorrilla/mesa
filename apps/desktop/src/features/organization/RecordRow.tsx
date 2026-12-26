import type { AuditStatus } from '@mesa/core';
import { counted, relativeAgo } from '@mesa/core/browser';
import { CircleAlert, CircleCheck } from 'lucide-react';
import { SettingRow } from '@/features/settings/SettingRow';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import type { Company } from './company';

/** What is said of the record: how it does, whether that is well, and what it means. */
function recordWords(company: Company, status: AuditStatus, now: number) {
  const waiting = status.pending
    ? `${counted(status.pending, 'record')} ${status.pending === 1 ? 'waits' : 'wait'}.`
    : '';
  const what = 'Sessions, stopped commands and cost. Never your conversations.';
  if (!status.sends)
    return {
      well: true,
      state: 'Not from this profile',
      line: `${company.title} collects the profile ${status.profiles?.join(', ')} alone.`,
    };
  const last = status.lastSent && relativeAgo(status.lastSent, now);
  if (status.scheduler === false)
    return {
      well: false,
      state: last ? `Last sent ${last}` : 'Not sent yet',
      line: `Nothing is sent until you install Mesa's scheduler, in Automations. ${waiting}`,
    };
  if (status.lastError)
    return {
      well: false,
      state: last ? `Last sent ${last}` : 'Not sent yet',
      line: `The last try did not work. You do not have to do anything: Mesa keeps the record and tries again every hour. ${waiting}`,
      why: status.lastError,
    };
  const how = status.scheduler ? 'Mesa sends it once an hour, also when its window is closed.' : '';
  return {
    well: true,
    state: last ? `Sent ${last}` : 'Not sent yet',
    line: `${what} ${how} ${waiting}`,
  };
}

/** How the record of the work here does, and why when the last try failed. */
export function RecordRow({ company, status }: { company: Company; status: AuditStatus }) {
  const now = useNow();
  const { well, state, line, why } = recordWords(company, status, now);
  return (
    <SettingRow
      icon={well ? CircleCheck : CircleAlert}
      iconClassName={well ? 'text-state-idle' : 'text-state-waiting'}
      title="Activity record"
      description={line.trim()}
      keywords="audit log sent organization company"
      control={
        <span
          data-testid="audit-state"
          className={cn('text-sm font-medium', !well && 'text-state-waiting')}
        >
          {state}
        </span>
      }
    >
      {why && <p className="break-words pl-7 text-xs text-muted-foreground">{why}</p>}
    </SettingRow>
  );
}
