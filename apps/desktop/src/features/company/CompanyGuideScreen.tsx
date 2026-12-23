import type { CompanySetup } from '@mesa/core';
import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { NamedSteps } from '@/components/NamedSteps';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { FinishStep } from './steps/FinishStep';
import { InviteStep } from './steps/InviteStep';
import { LibraryStep } from './steps/LibraryStep';
import { PartsStep } from './steps/PartsStep';
import { RecordStep } from './steps/RecordStep';
import { RulesStep } from './steps/RulesStep';
import { SharingStep } from './steps/SharingStep';
import { SignInStep } from './steps/SignInStep';
import { type CompanyGuide, type StepId, useCompanyGuide } from './useCompanyGuide';

const NAMES: Record<StepId, string> = {
  parts: 'Parts',
  rules: 'Rules',
  sharing: 'Sharing',
  'sign-in': 'Sign-in',
  record: 'Record',
  library: 'Skills',
  finish: 'Finish',
};

type Props = {
  team?: string;
  onTeam: (team: string | undefined) => void;
  onClose: () => void;
};

/**
 * Setting Mesa up for a company (CONTEXT.md, Company setup): its parts, a step for each picked one, and
 * the file or the invitation at the end. Every step is saved as it is left.
 */
export function CompanyGuideScreen({ onClose }: { onClose: () => void }) {
  const [team, setTeam] = useState<string>();
  return <Guide key={team ?? ''} team={team} onTeam={setTeam} onClose={onClose} />;
}

function Guide(props: Props) {
  const { team } = props;
  const guide = useCompanyGuide(team);
  const { setup, steps, step } = guide;
  return (
    <section data-testid="company-guide" data-step={step} className="mx-auto max-w-2xl space-y-4">
      <PageHeader
        title="Set up Mesa for a company"
        description={
          team
            ? `For the team ${team} alone. You can stop at any time and go on later.`
            : 'Pick what you need. You can stop at any time and go on later.'
        }
      >
        <Button variant="ghost" data-testid="company-close" onClick={props.onClose}>
          Save and close
        </Button>
      </PageHeader>
      {setup ? (
        <>
          <NamedSteps
            steps={steps.map((id) =>
              id === 'finish' && !setup.locks && setup.ready ? 'Invite' : NAMES[id],
            )}
            current={steps.indexOf(step)}
          />
          <Card>
            <CardContent>
              <Step key={step} {...props} guide={guide} setup={setup} />
            </CardContent>
          </Card>
        </>
      ) : (
        <Muted>{guide.error?.message ?? 'Opening the guide...'}</Muted>
      )}
    </section>
  );
}

function Step(props: Props & { guide: CompanyGuide; setup: CompanySetup }) {
  const { guide, setup } = props;
  const { step } = guide;
  if (step === 'parts') return <PartsStep guide={guide} setup={setup} />;
  if (step === 'finish') return setup.locks ? <FinishStep {...props} /> : <InviteStep {...props} />;
  const part = setup.parts.find(({ id }) => id === step);
  if (!part) return null;
  switch (step) {
    case 'rules':
      return <RulesStep guide={guide} setup={setup} part={part} />;
    case 'sharing':
      return <SharingStep guide={guide} setup={setup} part={part} />;
    case 'sign-in':
      return <SignInStep guide={guide} part={part} />;
    case 'record':
      return <RecordStep guide={guide} part={part} />;
    case 'library':
      return <LibraryStep guide={guide} setup={setup} part={part} />;
  }
}
