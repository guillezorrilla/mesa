import type { CompanySetup, LibraryHost, LibraryLook } from '@mesa/core';
import { useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { BITBUCKET_NEEDS } from '@/features/library/libraryWords';
import { useCall } from '@/lib/calls/useCommand';
import { GuideField } from '../../GuideField';
import { Question } from '../../Question';
import type { CompanyGuide } from '../../useCompanyGuide';
import { OwnerField } from './OwnerField';
import { useWouldMake } from './useWouldMake';

const HOSTS = [
  ['GitHub', 'GitHub'],
  ['Bitbucket', 'Bitbucket'],
] as const;
const FROM = [
  ['have', 'Yes, we have some', 'Mesa looks at them and uses what is there.'],
  ['new', 'No, start a new one', 'Mesa makes one private repository, and nothing else.'],
] as const;
const SITES = { GitHub: 'github.com', Bitbucket: 'bitbucket.org' };

/** Whether to share Skills, and from where: a repository that has some, or a new one. */
export function AskLibrary(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  onFound: (look: LibraryLook) => void;
  onMade: (invitation: string) => void;
}) {
  const { guide, setup } = props;
  const call = useCall();
  const [host, setHost] = useState<LibraryHost>('GitHub');
  const [from, setFrom] = useState<'have' | 'new'>();
  const [address, setAddress] = useState('');
  const [company, setCompany] = useState('');
  const asked = { company: company.trim(), name: setup.name, host };
  const makes = from === 'new' && asked.company !== '';
  const said = useWouldMake(makes ? `${host} ${asked.company}` : '', () =>
    call('library.start.look', asked),
  );
  const look = async () => {
    const typed = address.trim();
    // As people say it: owner/name alone is at the host they picked.
    const whole = /^[\w-]+\/[^/]+$/.test(typed) ? `${SITES[host]}/${typed}` : typed;
    const found = await guide.run('library.look', { repository: whole });
    if (found) props.onFound(found);
  };
  const make = async () => {
    const made = await guide.run('library.start', asked);
    if (made) props.onMade(made.invitation);
  };
  return (
    <Question
      guide={guide}
      title="Do you want to share skills and bots?"
      why="When one person improves a skill, everyone gets it. We suggest you set this up."
      given={[host, from, address, company]}
      fields={['repository']}
      next={
        from === 'have'
          ? 'Look inside'
          : said?.would
            ? `Make ${said.would.repository}`
            : from === 'new'
              ? 'Make it'
              : 'Continue'
      }
      working={from === 'have' ? 'Looking...' : 'Making it...'}
      disabled={from === 'have' ? !address.trim() : !said?.would}
      onNext={() => void (from === 'have' ? look() : make())}
      other={{
        label: 'Not now',
        onClick: () => void guide.notNow('library'),
      }}
    >
      <div className="grid gap-2">
        <p className="font-medium text-sm">Where does your company keep its code?</p>
        <ChoiceCards label="Host" value={host} choices={HOSTS} onChange={setHost} />
        {host === 'Bitbucket' && <p className="text-muted-foreground text-sm">{BITBUCKET_NEEDS}</p>}
      </div>
      <div className="grid gap-2">
        <p className="font-medium text-sm">Do you have skills there already?</p>
        <ChoiceCards label="Skills" value={from} choices={FROM} onChange={setFrom} />
      </div>
      {from === 'have' && (
        <GuideField
          field="repository"
          label="The repository's address"
          placeholder={`${SITES[host]}/larkfield/agent-skills`}
          value={address}
          onValue={setAddress}
          wrong={guide.wrong}
        />
      )}
      {from === 'new' && (
        <OwnerField host={host} value={company} onValue={setCompany} said={said} />
      )}
    </Question>
  );
}
