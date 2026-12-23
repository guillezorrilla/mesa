import { counted } from '@mesa/core/browser';
import { Eye } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { WelcomeDialog } from '@/features/company/welcome/WelcomeDialog';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';
import { useMatches } from '@/features/settings/useMatches';
import { useSettings } from '@/features/settings/useSettings';
import { useCommand, useOptional } from '@/lib/calls/useCommand';
import type { Company } from './company';
import { HeldRecords } from './HeldRecords';
import { ManagedList } from './ManagedList';
import { listedKeys, managedName } from './managedWords';
import { PersonRow } from './PersonRow';
import { RecordRow } from './RecordRow';
import { SignInRow } from './SignInRow';
import { useSignInContext } from './useSignIn';

/** How many steps that are left are named; the rest are counted. */
const NAMED = 3;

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
  const setup = useOptional('company.show', {}).data;
  const left = (setup?.steps ?? [])
    .filter(({ state }) => state === 'to-do' || state === 'locked')
    .map(({ title }) => title);
  const more = left.length - NAMED;
  const words = !setup?.begun
    ? {
        title: 'Set up Mesa for a company',
        text: 'For whoever looks after Mesa at a company: choose rules, sharing and sign-in for everyone there.',
        open: 'Open the guide',
      }
    : {
        title: `Mesa for ${setup.name || 'your company'}`,
        ...(left.length > 0
          ? {
              text: `Left to do: ${left.slice(0, NAMED).join(', ')}${more > 0 ? `, and ${more} more` : ''}.`,
              open: 'Continue',
            }
          : { text: 'It is all set up.', open: 'Open the guide' }),
      };
  return (
    <SettingSection
      id="guide"
      title="For a company"
      description="Optional. Mesa works the same without it."
    >
      <SettingRow
        title={words.title}
        description={words.text}
        keywords="organization admin device management managed guide set up"
        control={
          <Button size="sm" variant="outline" data-testid="company-guide-open" onClick={onGuide}>
            {words.open}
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
