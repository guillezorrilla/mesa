import { Play } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { botLabel } from '@/features/bots/botName';
import { usePauses } from '@/features/bots/pause/usePauses';
import type { Bots } from '@/features/bots/useBots';
import { useAct } from '@/lib/calls/useAct';

export function ResumeBotButton({
  bots,
  name,
  onChanged,
}: {
  bots: Bots;
  name: string;
  onChanged: () => void;
}) {
  const [confirm, setConfirm] = useState(false);
  const { resume } = usePauses(bots);
  const { act, acting } = useAct();
  const label = botLabel(name);
  const close = () => setConfirm(false);
  return (
    <>
      <Button size="sm" onClick={() => setConfirm(true)}>
        <Play />
        Resume {label}
      </Button>
      {confirm && (
        <ActionDialog
          testId="resume-automation-bot"
          title={`Resume ${label}?`}
          description={`This resumes all of ${label}'s rules, check-ins and waiting messages, including work outside this rule.`}
          submit={{ label: 'Resume bot', testId: 'resume-bot', disabled: acting }}
          onCancel={close}
          onSubmit={() =>
            void act(async () => {
              if (await resume(name)) {
                close();
                onChanged();
              }
              return undefined;
            })
          }
        />
      )}
    </>
  );
}
