import type { CompanySetup, JoinedLibrary } from '@mesa/core';
import { useState } from 'react';
import { BITBUCKET_NEEDS } from '@/features/library/libraryWords';
import { useCall } from '@/lib/calls/useCommand';
import { GuideRow } from '../../GuideRow';
import { Question } from '../../Question';
import type { CompanyGuide } from '../../useCompanyGuide';
import { OwnerField } from './OwnerField';
import { useWouldMake } from './useWouldMake';

/** Copies the library to the other host, and says what is left to do after. */
export function MoveLibrary(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  library: JoinedLibrary;
  onMoved: (invitation: string) => void;
  onBack: () => void;
}) {
  const { guide, setup, library } = props;
  const to = library.host === 'GitHub' ? 'Bitbucket' : 'GitHub';
  const call = useCall();
  const [company, setCompany] = useState('');
  const typed = company.trim();
  const said = useWouldMake(typed, async () => {
    const look = await call('library.move.look', { company: typed });
    if (!look.ok) return look;
    return { ok: true, data: { account: look.data.account, repository: look.data.to } };
  });
  const move = async () => {
    const moved = await guide.run('library.move', { company: typed });
    if (moved) props.onMoved(moved.invitation);
  };
  const macs = setup.locks;
  return (
    <Question
      guide={guide}
      title={`Move your library to ${to}`}
      why={`Mesa copies everything, with its history. ${setup.library?.repository ?? 'The old one'} on ${library.host} stays as it is until you delete it.`}
      given={typed}
      next={`Copy it to ${to}`}
      working="Copying..."
      disabled={!said?.would}
      onNext={() => void move()}
      other={{ label: 'Back', onClick: props.onBack }}
    >
      {to === 'Bitbucket' && <p className="text-muted-foreground text-sm">{BITBUCKET_NEEDS}</p>}
      <OwnerField host={to} value={company} onValue={setCompany} said={said} />
      <div>
        <p className="font-medium text-sm">What you do after</p>
        <ul>
          <GuideRow title={`Give your people access on ${to}`} />
          <GuideRow
            title={macs ? 'Send the new file for your Macs' : 'Send your people the new link'}
            line={
              macs
                ? 'Every Mac then changes over by itself'
                : 'Mesa shows them the old and the new place, and asks once'
            }
          />
        </ul>
      </div>
    </Question>
  );
}
