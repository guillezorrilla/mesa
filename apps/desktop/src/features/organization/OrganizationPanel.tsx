import type { AuditStatus } from '@mesa/core';
import { counted, relativeAgo } from '@mesa/core/browser';
import { CircleAlert, CircleCheck } from 'lucide-react';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';
import { useMatches } from '@/features/settings/useMatches';
import { useSettings } from '@/features/settings/useSettings';
import { useCommand } from '@/lib/useCommand';
import { cn } from '@/lib/utils';
import type { Company } from './company';
import { HeldRecords } from './HeldRecords';
import { listedKeys, managedName, managedValue } from './managedWords';
import { PersonRow } from './PersonRow';
import { SignInRow } from './SignInRow';
import { useSignInContext } from './useSignIn';

/** Settings > Organization: the company, whom it knows here, its Audit log, and all it decides. */
export function OrganizationPanel() {
  const { config, company } = useSettings();
  const audit = useCommand('audit.status');
  const status = audit.data;
  const signIn = useSignInContext();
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
        description={`${company.title} decides some settings on this Mac.`}
      >
        {signIn && <SignInRow company={company} signIn={signIn} />}
        {status?.person && !signIn?.status?.person && (
          <PersonRow
            avatar={status.person.split('@')[0]}
            title={status.person}
            text="Who your work on this Mac is recorded for"
          />
        )}
        {status?.sink && <RecordRow company={company} status={status} />}
        {status?.sends && Boolean(status.held) && (
          <HeldRecords company={company} held={status.held ?? 0} onSent={audit.refresh} />
        )}
      </SettingSection>
      {keys.length > 0 && (
        <SettingSection
          id="set"
          title={`Set by ${company.name}`}
          description={`${counted(keys.length, 'setting')}. To change one, ask your IT team. Every other setting is yours.`}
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
      )}
    </>
  );
}

/** What is said of the record: how it does, whether that is well, and what it means. */
function recordWords(company: Company, status: AuditStatus) {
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
  const last = status.lastSent && relativeAgo(status.lastSent, Date.now());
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
