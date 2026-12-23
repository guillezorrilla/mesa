import { counted } from '@mesa/core/browser';
import { Archive } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { SettingRow } from '@/features/settings/SettingRow';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import type { Company } from './company';

/** Records that came with moved projects: the company gets them only on this yes. */
export function HeldRecords(props: {
  company: Company;
  held: number;
  onSent: () => Promise<void>;
}) {
  const { company, held } = props;
  const [asking, setAsking] = useState(false);
  const { acting, act } = useAct();
  const run = useRun();
  const records = counted(held, 'older record');
  return (
    <>
      <SettingRow
        icon={Archive}
        title="Held back"
        description={`${records} came with projects from another profile. ${company.title} does not have them.`}
        keywords="audit log moved projects organization company"
        control={
          <Button
            size="sm"
            variant="outline"
            data-testid="held-send"
            onClick={() => setAsking(true)}
          >
            Send them...
          </Button>
        }
      />
      {asking && (
        <ActionDialog
          testId="held-dialog"
          title={`Send ${records} to ${company.name}?`}
          description="They are from before the projects came to this profile. What is sent cannot be taken back."
          submit={{ label: 'Send them', testId: 'held-yes', disabled: acting }}
          onSubmit={() =>
            void act(async () => {
              if (!(await run('audit.include'))) return undefined;
              setAsking(false);
              await props.onSent();
              return undefined;
            })
          }
          onCancel={() => !acting && setAsking(false)}
        />
      )}
    </>
  );
}
