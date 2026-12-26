import type { CompanySetup } from '@mesa/core';
import { useState } from 'react';
import { RetryState } from '@/components/status/RetryState';
import { GuideRail } from './GuideRail';
import { Middle } from './Middle';
import { CheckStep } from './steps/CheckStep';
import { CompanyStep } from './steps/CompanyStep';
import { EndStep } from './steps/EndStep';
import { LibraryStep } from './steps/library/LibraryStep';
import { MacsStep } from './steps/MacsStep';
import { PeopleStep } from './steps/people/PeopleStep';
import { RulesStep } from './steps/RulesStep';
import { RecordStep } from './steps/record/RecordStep';
import { SharingStep } from './steps/SharingStep';
import { ServerStep } from './steps/server/ServerStep';
import { SignInStep } from './steps/signin/SignInStep';
import { type CompanyGuide, useCompanyGuide } from './useCompanyGuide';

/**
 * Setting Mesa up for a company (CONTEXT.md, Company setup): every step in a list, and one question at a
 * time beside it.
 */
export function CompanyGuideScreen({ onClose }: { onClose: () => void }) {
  const [team, setTeam] = useState<string>();
  return <Guide key={team ?? ''} team={team} onTeam={setTeam} onClose={onClose} />;
}

type Props = {
  team?: string;
  onTeam: (team: string | undefined) => void;
  onClose: () => void;
};

function Guide(props: Props) {
  const { team, onClose } = props;
  const guide = useCompanyGuide(team);
  const { setup, step } = guide;
  if (!setup)
    return guide.error ? (
      <RetryState
        title="The guide did not open"
        message={guide.error.message}
        onRetry={() => void guide.refresh()}
      />
    ) : (
      <Middle>Opening the guide</Middle>
    );
  return (
    // It fills the window, past the padding other screens keep.
    <section
      data-testid="company-guide"
      data-step={step}
      className="@container -mx-6 -my-5 grid min-h-[calc(100%+2.5rem)]"
    >
      <div className="grid min-w-0 content-start @4xl:grid-cols-[17rem_minmax(0,1fr)] @4xl:content-stretch">
        <GuideRail
          setup={setup}
          step={step}
          team={team}
          onStep={guide.go}
          onEveryone={() => props.onTeam(undefined)}
        />
        <div className="px-6 py-6 @4xl:py-10">
          <Step key={step} guide={guide} setup={setup} onTeam={props.onTeam} onClose={onClose} />
        </div>
      </div>
    </section>
  );
}

function Step(props: Omit<Props, 'team'> & { guide: CompanyGuide; setup: CompanySetup }) {
  const { guide, setup } = props;
  const { step } = guide;
  switch (step) {
    case 'company':
      return <CompanyStep guide={guide} setup={setup} />;
    case 'check':
      return <CheckStep guide={guide} setup={setup} />;
    case 'macs':
      return <MacsStep guide={guide} setup={setup} onTeam={props.onTeam} />;
    case 'people':
      return <PeopleStep guide={guide} setup={setup} />;
    case 'end':
      return <EndStep guide={guide} setup={setup} onClose={props.onClose} />;
  }
  const part = setup.parts.find(({ id }) => id === step);
  if (!part) return null;
  switch (step) {
    case 'rules':
      return <RulesStep guide={guide} setup={setup} part={part} />;
    case 'library':
      return <LibraryStep guide={guide} setup={setup} part={part} />;
    case 'sharing':
      return <SharingStep guide={guide} setup={setup} part={part} />;
    case 'sign-in':
      return <SignInStep guide={guide} part={part} />;
    case 'record':
      return <RecordStep guide={guide} part={part} />;
    case 'server':
      return <ServerStep guide={guide} part={part} />;
  }
}
