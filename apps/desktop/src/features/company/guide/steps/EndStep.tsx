import type { CompanySetup } from '@mesa/core';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { GuideRow } from '../GuideRow';
import { PreviewDialog } from '../PreviewDialog';
import { Question } from '../Question';
import type { CompanyGuide } from '../useCompanyGuide';

/** Everything is answered, looked over and sent; each part can still be changed. */
export function EndStep(props: { guide: CompanyGuide; setup: CompanySetup; onClose: () => void }) {
  const { guide, setup } = props;
  const [preview, setPreview] = useState(false);
  const decided = setup.steps.filter(({ id }) => !['check', 'macs', 'people'].includes(id));
  return (
    <>
      <Question
        guide={guide}
        title={`${setup.name} is ready`}
        why={
          setup.locks
            ? 'Your rules work on a Mac once the file is added there.'
            : 'People join when they open your link.'
        }
        next="Done"
        onNext={props.onClose}
        other={{ label: 'See what they get', onClick: () => setPreview(true) }}
      >
        <ul>
          {decided.map(({ id, title, state, answer }) => (
            <GuideRow key={id} title={title} line={answer ?? 'Not now'}>
              <Button type="button" size="sm" variant="outline" onClick={() => guide.go(id)}>
                {state === 'not-now' ? 'Set up' : 'Change'}
              </Button>
            </GuideRow>
          ))}
        </ul>
      </Question>
      {preview && (
        <PreviewDialog team={guide.team} locks={setup.locks} onClose={() => setPreview(false)} />
      )}
    </>
  );
}
