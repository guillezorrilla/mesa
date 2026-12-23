import type { CompanyPart, CompanySetup } from '@mesa/core';
import { useState } from 'react';
import { ChoiceCards } from '@/components/ChoiceCards';
import { Button } from '@/components/ui/button';
import { BucketSetup } from '@/features/settings/sharing/setup/BucketSetup';
import { useCommand } from '@/lib/useCommand';
import { Caution } from '../Caution';
import { GuideStep } from '../GuideStep';
import type { CompanyGuide } from '../useCompanyGuide';

type Who = 'company' | 'own' | 'off';

/** Who can open a shared session, and where it is kept. */
export function SharingStep(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  part: CompanyPart;
}) {
  const { guide, setup } = props;
  const { answers } = props.part;
  const [who, setWho] = useState<Who>(
    answers['sharing.enabled'] === false
      ? 'off'
      : answers['sharing.store'] === 'own'
        ? 'own'
        : 'company',
  );
  const [making, setMaking] = useState(false);
  const store = useCommand('share.store');
  const bucket = store.data?.key ? store.data.bucket : null;
  if (making) return <BucketSetup start={{ company: true }} onClose={() => setMaking(false)} />;
  const choices = [
    [
      'company',
      `Only people at ${setup.name}`,
      "Encrypted, in Mesa's store. It costs nothing, and people have nothing to do.",
    ],
    ['own', 'The same, in our own storage', 'Such as AWS or Google Cloud.'],
    ['off', 'Nobody', 'Turn sharing off.'],
  ] as const;
  return (
    <GuideStep
      guide={guide}
      title="Who can open a shared session?"
      given={who}
      trying="Saving, reading and deleting a test file..."
      disabled={who === 'own' && !bucket}
      onSubmit={() =>
        void (who === 'off'
          ? guide.answer('sharing', { 'sharing.enabled': false })
          : who === 'own'
            ? guide.answer('sharing', { 'sharing.audience': 'company', 'sharing.store': 'own' }, {})
            : guide.answer('sharing', { 'sharing.audience': 'company' }))
      }
    >
      <ChoiceCards label="Who" value={who} choices={choices} onChange={setWho} />
      {who === 'own' && (
        <>
          <div className="flex items-center justify-between gap-3 rounded-lg border px-4 py-3 text-sm">
            {bucket ? <span>Your bucket: {bucket.bucket}</span> : <span>No storage yet.</span>}
            <Button
              type="button"
              size="sm"
              variant="outline"
              data-testid="make-bucket"
              onClick={() => setMaking(true)}
            >
              {bucket ? 'Use another' : 'Set it up'}
            </Button>
          </div>
          <Caution>Your provider may charge for it. Each person adds a key once.</Caution>
        </>
      )}
    </GuideStep>
  );
}
