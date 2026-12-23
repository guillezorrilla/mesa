import type { CompanyPart, CompanySetup } from '@mesa/core';
import { useState } from 'react';
import { ChoiceCards } from '@/components/ChoiceCards';
import { Question } from '../Question';
import type { CompanyGuide } from '../useCompanyGuide';

const ANSWERS = {
  company: { 'sharing.audience': 'company' },
  own: { 'sharing.audience': 'company', 'sharing.store': 'own' },
  anyone: { 'sharing.enabled': true },
  off: { 'sharing.enabled': false },
} as const;
type Who = keyof typeof ANSWERS;

const whoOf = ({ answers, done }: CompanyPart): Who | undefined =>
  !done
    ? undefined
    : answers['sharing.enabled'] === false
      ? 'off'
      : answers['sharing.store'] === 'own'
        ? 'own'
        : answers['sharing.audience']
          ? 'company'
          : 'anyone';

/** Who can open a session someone shares. Nothing is picked for the admin. */
export function SharingStep(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  part: CompanyPart;
}) {
  const { guide, setup } = props;
  const before = whoOf(props.part);
  const [who, setWho] = useState(before);
  const choices: [Who, string, string][] = [
    [
      'company',
      `Only people at ${setup.name}`,
      'We suggest this one. It costs nothing, and people do nothing for it.',
    ],
    ['anyone', 'Anyone with the link', 'Also people outside your company.'],
    ['off', 'Nobody', 'Turns sharing off.'],
  ];
  // Only mesa company set picks it, and it is kept.
  if (before === 'own')
    choices.unshift(['own', 'Only your people, in your own storage', 'As you set it up.']);
  return (
    <Question
      guide={guide}
      title="Who can open a session someone shares?"
      why="People can share a session as a link, to show a colleague what an agent did."
      given={who}
      next="Continue"
      disabled={!who}
      onNext={() =>
        who && void guide.set('sharing', ANSWERS[who]).then((next) => next && guide.next(next))
      }
    >
      <ChoiceCards label="Who" value={who} choices={choices} onChange={setWho} />
    </Question>
  );
}
