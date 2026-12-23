import type { CompanySetup } from '@mesa/core';
import { CopyField } from '@/components/CopyField';
import { NumberedStep } from '@/components/NumberedStep';
import { StepFoot } from '@/components/StepFoot';
import type { CompanyGuide } from '../useCompanyGuide';
import { LibraryAccess } from './LibraryAccess';

/** The end of a setup that locks nothing: the invitation to send. */
export function InviteStep(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  onClose: () => void;
}) {
  const link = props.setup.parts.find(({ id }) => id === 'library')?.answers['library.invitation'];
  return (
    <div className="grid gap-4">
      <h3 className="font-semibold text-base">Invite your people</h3>
      <p className="text-sm">
        Nothing is locked. Rules, sign-in and the activity record need device management.
      </p>
      <ol className="grid gap-5">
        <NumberedStep n={1} title="Give them access">
          <LibraryAccess />
        </NumberedStep>
        <NumberedStep n={2} title="Send them the invitation" line="They open it in Mesa.">
          <CopyField
            value={typeof link === 'string' ? link : undefined}
            testId="company-invitation"
          />
        </NumberedStep>
      </ol>
      <StepFoot onBack={props.guide.back} next="Done" onNext={props.onClose} />
    </div>
  );
}
