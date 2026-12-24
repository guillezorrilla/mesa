import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { StepSection } from '@/components/steps/StepSection';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import { MachinePage } from '../dialog/MachinePage';
import { RulesNote } from '../RulesNote';
import { GROUPS, type GroupId, groupDone } from './groups';
import { SetupGroup } from './SetupGroup';
import { type Look, useSetup } from './useSetup';

/** What a machine still needs, in four parts with the next one open: a step is done when the machine shows it is. */
export function SetupPage(props: {
  name: string;
  /** Shows the machine; none while the window shows it already. */
  onOpen: (() => void) | undefined;
  onClose: () => void;
}) {
  const { name, onOpen, onClose } = props;
  const { known, changed } = usePlace();
  const { setup, error, looking, look } = useSetup(name);
  /** The part a person opened or folded; undefined is the next one to do. */
  const [picked, setPicked] = useState<GroupId | 'none'>();
  const groups = GROUPS.map((group) => {
    const steps = setup?.steps.filter((step) => group.steps.includes(step.id)) ?? [];
    return { ...group, steps, done: !!setup && groupDone(group.id, steps) };
  }).filter((group) => !setup || group.steps.length > 0);
  // With every part done the last stays open, for the phone.
  const shown = picked ?? (groups.find((group) => !group.done) ?? groups.at(-1))?.id;
  const finished = groups.filter((group) => group.done).length;
  const ready = !!setup && finished === groups.length;
  const usable = groups.every((group) => group.done || !['ready', 'notes'].includes(group.id));
  const onLook: Look = async (change) => {
    if (!change) changed(name);
    await look(change);
    setPicked(undefined);
  };
  const line = !setup
    ? 'Four short parts. Mesa does what it can by itself.'
    : ready
      ? `${name} is ready. You can start sessions on it.`
      : `${finished} of ${groups.length} parts done. You can close this and come back from Settings, Machines.`;
  return (
    <MachinePage
      title={`Set up ${name}`}
      line={error && !setup ? `${name} is in your list. It does not answer yet.` : line}
      foot={
        <div className="flex items-center justify-end gap-2">
          <Button variant={onOpen || !ready ? 'outline' : 'default'} onClick={onClose}>
            {ready ? 'Done' : 'Later'}
          </Button>
          {onOpen && (
            <Button
              variant={ready ? 'default' : 'outline'}
              disabled={!setup || !usable}
              onClick={onOpen}
            >
              Open {name}
            </Button>
          )}
        </div>
      }
    >
      <RulesNote company={known?.company} />
      {error && (
        <div className="space-y-2">
          <ErrorLine>{error}</ErrorLine>
          <Button size="sm" variant="outline" disabled={looking} onClick={() => void look()}>
            {looking ? 'Checking' : 'Check again'}
          </Button>
        </div>
      )}
      {!setup && !error && (
        <Working>Looking at what {name} has already. This can take half a minute.</Working>
      )}
      <ol className="space-y-2">
        {groups.map((group, index) => {
          const open = !!setup && group.id === shown;
          return (
            <StepSection
              key={group.id}
              n={index + 1}
              title={group.title}
              line={group.line}
              done={group.done}
              open={open}
              keep
              onToggle={setup && (() => setPicked(open ? 'none' : group.id))}
            >
              <SetupGroup
                id={group.id}
                machine={name}
                steps={group.steps}
                terminal={setup?.terminal ?? ''}
                looking={looking}
                onLook={onLook}
              />
            </StepSection>
          );
        })}
      </ol>
    </MachinePage>
  );
}
