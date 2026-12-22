import type { AuditStatus } from '@mesa/core';
import { counted, relativeAgo } from '@mesa/core/browser';
import { CircleAlert, CircleCheck } from 'lucide-react';
import { Muted } from '@/components/Muted';
import { PersonAvatar } from '@/components/PersonAvatar';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';
import { useMatches } from '@/features/settings/useMatches';
import { useSettings } from '@/features/settings/useSettings';
import { useCommand } from '@/lib/useCommand';
import { cn } from '@/lib/utils';
import type { Company } from './company';
import { listedKeys, managedName, managedValue } from './managedWords';

/** Settings > Organization: the company, whom it knows here, its Audit log, and all it decides. */
export function OrganizationPanel() {
  const { config, company } = useSettings();
  const status = useCommand('audit.status').data;
  const keys = listedKeys(config.managed ?? []);
  const matches = useMatches(
    `organization company managed set by ${keys.map(managedName).join(' ')}`,
  );
  if (!company) return null;
  return (
    <>
      <SettingSection
        id="company"
        title={company.title}
        description={`${company.title} decides some settings on this Mac. To change one, ask your IT team.`}
      >
        {status?.person && <PersonRow person={status.person} />}
        {status?.sink && <RecordRow company={company} status={status} />}
      </SettingSection>
      <SettingSection
        id="set"
        title={`Set by ${company.name}`}
        description={`${counted(keys.length, 'setting')}. You can change every other one.`}
      >
        <dl
          data-setting-row
          hidden={!matches}
          data-testid="managed-list"
          className="divide-y rounded-lg border bg-card/60"
        >
          {keys.map((key) => (
            <div key={key} className="flex items-center justify-between gap-4 px-4 py-2 text-sm">
              <dt className="shrink-0">{managedName(key)}</dt>
              <dd className="min-w-0 break-words text-right text-muted-foreground">
                {managedValue(company, key)}
              </dd>
            </div>
          ))}
        </dl>
      </SettingSection>
    </>
  );
}

function PersonRow({ person }: { person: string }) {
  const matches = useMatches(`person ${person}`);
  return (
    <div
      data-setting-row
      hidden={!matches}
      className="flex items-center gap-3 rounded-lg border bg-card/60 px-4 py-3 [&[hidden]]:hidden"
    >
      <PersonAvatar name={person.split('@')[0]} className="size-8 text-xs" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm">{person}</p>
        <Muted size="xs">Who your work on this Mac is recorded for</Muted>
      </div>
    </div>
  );
}

/** What is said of the record: how it does, whether that is well, and what it means. */
function recordWords(company: Company, status: AuditStatus) {
  const waiting = status.pending
    ? `${counted(status.pending, 'record')} ${status.pending === 1 ? 'waits' : 'wait'} for the next hour.`
    : '';
  const what = 'Sessions, stopped commands and cost. Never your conversations.';
  if (!status.sends)
    return {
      well: true,
      state: 'Not from this profile',
      line: `${company.title} collects the profile ${status.profiles?.join(', ')} alone.`,
    };
  const last = status.lastSent && relativeAgo(status.lastSent, Date.now());
  if (status.scheduler === false)
    return {
      well: false,
      state: last ? `Last sent ${last}` : 'Not sent yet',
      line: `Nothing is sent until Mesa's scheduler is on: mesa automations install. ${waiting}`,
    };
  if (status.lastError)
    return {
      well: false,
      state: last ? `Last sent ${last}` : 'Not sent yet',
      line: `The last try did not work. You do not have to do anything: Mesa keeps the record and tries again every hour. ${waiting}`,
      why: status.lastError,
    };
  return { well: true, state: last ? `Sent ${last}` : 'Not sent yet', line: `${what} ${waiting}` };
}

function RecordRow({ company, status }: { company: Company; status: AuditStatus }) {
  const { well, state, line, why } = recordWords(company, status);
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
