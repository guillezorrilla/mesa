import type { CompanyPart, CompanySetup, LibraryHost } from '@mesa/core';
import { useState } from 'react';
import { ChoiceCards } from '@/components/ChoiceCards';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { useAct } from '@/lib/useAct';
import { useCall, useCommand } from '@/lib/useCommand';
import { Caution } from '../Caution';
import { GuideField } from '../GuideField';
import { GuideStep } from '../GuideStep';
import type { CompanyGuide, Wrong } from '../useCompanyGuide';

type From = 'kept' | 'here' | 'GitHub' | 'Bitbucket' | 'have';
const SIGNED =
  'https://github.com/guillezorrilla/mesa/blob/main/docs/adr/0042-company-library-signed-git-repository.md';

/** The library everyone gets: a new one, made on a press that names the account and the repository, or one there is. */
export function LibraryStep(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  part: CompanyPart;
}) {
  const { guide, setup } = props;
  const call = useCall();
  const { acting, act } = useAct();
  const status = useCommand('library.status');
  const here = status.data?.joined ? status.data : undefined;
  const kept = props.part.answers['library.invitation'];
  const [picked, setPicked] = useState<From>();
  const [company, setCompany] = useState('');
  const [link, setLink] = useState('');
  /** What a press would make, once Mesa knows it. */
  const [look, setLook] = useState<{ account: string; repository: string }>();
  const [refused, setRefused] = useState<Wrong>();
  const from = picked ?? (kept ? 'kept' : here ? 'here' : 'GitHub');
  const host: LibraryHost | undefined =
    from === 'GitHub' || from === 'Bitbucket' ? from : undefined;
  const changed = () => {
    setLook(undefined);
    setRefused(undefined);
    guide.changed();
  };
  const choices = [
    ...(kept
      ? [['kept', 'Keep the library you chose', 'It is in this setup already.'] as const]
      : []),
    ...(here
      ? kept
        ? []
        : [['here', `${here.name}'s library`, 'The one this Mac uses.'] as const]
      : [
          ['GitHub', 'A new one on GitHub', 'In a private repository of your company.'] as const,
          [
            'Bitbucket',
            'A new one on Bitbucket (untested)',
            'In a private repository too.',
          ] as const,
        ]),
    ['have', kept || here ? 'Another one' : 'We have one', 'Paste its invitation.'] as const,
  ];
  const refuse = (error: { message: string }) =>
    setRefused({ message: error.message, field: 'library.company' });
  const make = (at: LibraryHost) =>
    act(async () => {
      setRefused(undefined);
      const asked = { company: company.trim(), name: setup.name, host: at };
      if (!look) {
        const would = await call('library.look', asked);
        if (would.ok) setLook(would.data);
        else refuse(would.error);
        return undefined;
      }
      const made = await call('library.start', asked);
      if (!made.ok) {
        refuse(made.error);
        return undefined;
      }
      await status.refreshEverywhere();
      setPicked(undefined);
      setLook(undefined);
      await guide.answer('library', {}, {});
      return undefined;
    });
  const { works } = guide;
  return (
    <GuideStep
      guide={guide}
      title="Where is your library?"
      given={link}
      fields={['library.invitation']}
      next={look && host ? `Make it on ${host}` : undefined}
      busy={acting}
      disabled={!status.data || (host ? !company.trim() : from === 'have' && !link.trim())}
      trying="Reading the library..."
      onSubmit={() =>
        void (host
          ? make(host)
          : guide.answer(
              'library',
              from === 'here' ? {} : { 'library.invitation': from === 'kept' ? kept : link },
              {},
            ))
      }
    >
      <ChoiceCards
        label="Library"
        value={from}
        choices={choices}
        onChange={(next) => {
          setPicked(next);
          changed();
        }}
      />
      {host && (
        <GuideField
          field="library.company"
          label={host === 'GitHub' ? 'Your company on GitHub' : 'Your workspace on Bitbucket'}
          placeholder="larkfield"
          value={company}
          onValue={(value) => {
            setCompany(value);
            changed();
          }}
          wrong={refused}
        />
      )}
      {from === 'have' && (
        <GuideField
          field="library.invitation"
          label="Its invitation"
          placeholder="mesa://library#..."
          value={link}
          onValue={(value) => {
            setLink(value);
            changed();
          }}
          wrong={guide.wrong}
        />
      )}
      {look && host && (
        <p data-testid="library-look" className="rounded-lg border px-4 py-3 text-sm">
          Mesa makes the private repository <strong>{look.repository}</strong> with the account{' '}
          <strong>{look.account}</strong>. This Mac then uses the library too.
        </p>
      )}
      {works?.part === 'library' && works.asksApproval === false && (
        <Caution>
          Anyone who can write to this library can change a skill on every Mac.{' '}
          {works.rulesPage && (
            <>
              <ExternalLink href={works.rulesPage}>Ask for a second person's approval</ExternalLink>
              .
            </>
          )}
          {works.rulesPage?.startsWith('https://github.com/') &&
            ' On the free GitHub plan a private repository cannot.'}
        </Caution>
      )}
      <Muted size="xs">
        Who may approve a change is set there, not in Mesa. For the strictest way, see{' '}
        <ExternalLink href={SIGNED}>signed approvals</ExternalLink>.
      </Muted>
    </GuideStep>
  );
}
