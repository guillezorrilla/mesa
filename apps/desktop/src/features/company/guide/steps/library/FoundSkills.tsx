import type { CompanySetup, LibraryLook } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { Muted } from '@/components/text/Muted';
import { GuideRow } from '../../GuideRow';
import { Question } from '../../Question';
import type { CompanyGuide } from '../../useCompanyGuide';

const named = (skills: readonly { name: string }[]) => {
  const names = skills.slice(0, 3).map(({ name }) => name);
  const more = skills.length - names.length;
  return more > 0 ? `${names.join(', ')} and ${more} more` : names.join(', ');
};

/** What Mesa found in a repository: what can be shared, what cannot and why, and where it should live. */
export function FoundSkills(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  look: LibraryLook;
  onAsked: () => void;
  onMade: (invitation?: string) => void;
  onBack: () => void;
}) {
  const { guide, setup, look } = props;
  const { ready, change, inPlace } = look;
  const [use, setUse] = useState<'same' | 'copy'>(inPlace ? 'same' : 'copy');
  const [owner = ''] = look.repository.split('/');
  const setups = ready.filter(({ setup }) => setup);
  const back = { label: 'Back', onClick: props.onBack };
  const adopt = async () => {
    const adopted = await guide.run('library.adopt', { repository: look.url, name: setup.name });
    if (adopted) adopted.adopted ? props.onMade() : props.onAsked();
  };
  const copy = async () => {
    const made = await guide.run('library.start', {
      company: owner,
      name: setup.name,
      host: look.host,
      from: look.url,
    });
    if (made) props.onMade(made.invitation);
  };
  if (look.library)
    return (
      <Question
        guide={guide}
        title={`This is ${look.library}'s shared library already`}
        why={`It is in ${look.repository}. This Mac then uses it too.`}
        next="Use it"
        working="Reading it..."
        onNext={() => void adopt()}
        other={back}
      />
    );
  const found = ready.length + change.length;
  return (
    <Question
      guide={guide}
      title={found ? `Mesa found ${counted(found, 'skill')}` : 'Mesa found no skills'}
      why={`In ${look.repository}. Nothing was changed there.`}
      given={use}
      next={use === 'same' ? 'Open a pull request' : 'Copy them'}
      working={use === 'same' ? 'Opening it...' : 'Copying them...'}
      disabled={ready.length === 0}
      onNext={() => void (use === 'same' ? adopt() : copy())}
      other={back}
    >
      <ul>
        {ready.length > 0 && (
          <GuideRow
            title={`${ready.length} ${ready.length === 1 ? 'is' : 'are'} ready to share`}
            line={named(ready)}
          />
        )}
        {change.map(({ name, why }) => (
          <GuideRow key={name} title={`${name} needs a change first`} line={why} />
        ))}
      </ul>
      {ready.length > 0 && (
        <div className="grid gap-2">
          <p className="font-medium text-sm">Where should they live?</p>
          <ChoiceCards
            label="Where"
            value={use}
            choices={[
              ...(inPlace
                ? [
                    [
                      'same',
                      'Where they are now',
                      'We suggest this one. Your team keeps working there as before.',
                    ] as const,
                  ]
                : []),
              [
                'copy',
                'In a new private repository',
                `Mesa copies them to ${owner}/mesa-library.${inPlace ? ' Pick this if the old one also holds code that not everyone may see.' : ''}`,
              ],
            ]}
            onChange={setUse}
          />
          {look.whyNot && <Muted size="xs">They cannot stay where they are: {look.whyNot}</Muted>}
          {inPlace && setups.length > 0 && (
            <Muted size="xs">
              {named(setups)} {setups.length === 1 ? 'is' : 'are'} in .claude/skills, your team's
              own setup. Only a copy can share {setups.length === 1 ? 'it' : 'them'}.
            </Muted>
          )}
        </div>
      )}
    </Question>
  );
}
