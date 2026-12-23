import type { AuditStatus } from '@mesa/core';
import { counted, relativeAgo } from '@mesa/core/browser';
import { CircleAlert, CircleCheck, Eye } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { WelcomeDialog } from '@/features/company/welcome/WelcomeDialog';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';
import { useMatches } from '@/features/settings/useMatches';
import { useSettings } from '@/features/settings/useSettings';
import { useCommand, useOptional } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import type { Company } from './company';
import { HeldRecords } from './HeldRecords';
import { ManagedList } from './ManagedList';
import { listedKeys, managedName } from './managedWords';
import { PersonRow } from './PersonRow';
import { SignInRow } from './SignInRow';
import { useSignInContext } from './useSignIn';

/**
 * Settings > Organization: the company, whom it knows here, its Audit log, and all it decides; then the
 * guide for whoever sets Mesa up for one.
 */
export function OrganizationPanel({ onGuide }: { onGuide: () => void }) {
  const { company } = useSettings();
  return (
    <>
      {company && <CompanySections company={company} />}
      <GuideSection onGuide={onGuide} />
    </>
  );
}

function CompanySections({ company }: { company: Company }) {
  const { config } = useSettings();
  const audit = useCommand('audit.status');
  const status = audit.data;
  const signIn = useSignInContext();
  const keys = listedKeys(config.managed ?? []);
  const matches = useMatches(
    `organization company managed set by ${keys.map(managedName).join(' ')}`,
  );
  return (
    <>
      <SettingSection
        id="company"
        title={company.title}
        description={`${company.title} decides some settings on this Mac.`}
      >
        {signIn && <SignInRow company={company} signIn={signIn} />}
        <ToldRow company={company} />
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
          <div data-setting-row hidden={!matches}>
            <ManagedList company={company} keys={keys} />
          </div>
        </SettingSection>
      )}
    </>
  );
}

function GuideSection({ onGuide }: { onGuide: () => void }) {
  return (
    <SettingSection
      id="guide"
      title="For a company"
      description="Optional. Mesa works the same without it."
    >
      <SettingRow
        title="Set up Mesa for a company"
        description="For whoever looks after Mesa at a company: choose rules, sharing and sign-in for everyone there."
        keywords="organization admin device management managed guide"
        control={
          <Button size="sm" variant="outline" data-testid="company-guide-open" onClick={onGuide}>
            Open the guide
          </Button>
        }
      />
    </SettingSection>
  );
}

/** The page the person saw once, to read again. */
function ToldRow({ company }: { company: Company }) {
  const [open, setOpen] = useState(false);
  const told = useOptional('company.welcome');
  if (!told.data?.managed) return null;
  return (
    <SettingRow
      icon={Eye}
      title={`What ${company.name} can see`}
      description="And what it cannot, and what it set."
      keywords="organization company privacy"
      control={
        <Button
          size="sm"
          variant="outline"
          data-testid="company-told"
          onClick={() => setOpen(true)}
        >
          Read it
        </Button>
      }
    >
      {open && (
        <WelcomeDialog
          told={told.data}
          onRead={() => {
            setOpen(false);
            void told.refreshEverywhere();
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </SettingRow>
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
  const how = status.scheduler ? 'Mesa sends it once an hour, also when its window is closed.' : '';
  return {
    well: true,
    state: last ? `Sent ${last}` : 'Not sent yet',
    line: `${what} ${how} ${waiting}`,
  };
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
