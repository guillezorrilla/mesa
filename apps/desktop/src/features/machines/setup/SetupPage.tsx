import type { SetupStep } from '@mesa/core';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { StepSection } from '@/components/steps/StepSection';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import { MachinePage } from '../dialog/MachinePage';
import { RulesNote } from '../RulesNote';
import { GROUPS, type GroupId } from './groups';
import { SetupGroup } from './SetupGroup';
import { type Look, useSetup } from './useSetup';

/** What a machine still needs, in four parts with the next one open: a step is done when the machine shows it is. */
export function SetupPage(props: {
  name: string;
  /** Shows the machine; none while the window shows it already. */
  onOpen: (() => void) | undefined;
  /** Shows the move of this Mac to it. */
  onMove: () => void;
  onClose: () => void;
}) {
  const { name, onOpen, onClose } = props;
  const { known, changed } = usePlace();
  const { setup, error, looking, look } = useSetup(name);
  /** The part a person opened or folded; undefined is the next one to do. */
  const [picked, setPicked] = useState<GroupId | 'none'>();
  const groups = GROUPS.map((group) => {
    const steps = setup?.steps.filter((step) => group.steps.includes(step.id)) ?? [];
    return { ...group, steps, done: !!setup && !steps.some((step) => step.needed) };
  }).filter((group) => !setup || group.steps.length > 0);
  // With every part done the last stays open, for the phone.
  const shown = picked ?? (groups.find((group) => !group.done) ?? groups.at(-1))?.id;
  const finished = groups.filter((group) => group.done).length;
  const ready = !!setup && finished === groups.length;
  // Sessions run there without the services and the copy.
  const usable = !setup?.steps.some(
    (step) => step.needed && ['mesa', 'tools', 'stay', 'vault'].includes(step.id),
  );
  /** Reads the machine for `group`, then goes on to the next part when that settled a step of it. */
  const lookFor =
    (group: GroupId): Look =>
    async (change) => {
      const open = (all: readonly SetupStep[] = []) =>
        all.filter(
          ({ id, state }) =>
            GROUPS.find((each) => each.id === group)?.steps.includes(id) &&
            (state === 'todo' || state === 'waits'),
        ).length;
      if (!change) changed(name);
      const before = open(setup?.steps);
      const read = await look(change);
      // Another part the person opened since stays open.
      if (read && open(read.steps) < before) setPicked((now) => (now === group ? undefined : now));
      return read;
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
      {setup?.steps.some((step) => step.id === 'mesa' && step.state === 'done') && (
        <div className="flex items-center justify-between gap-4 rounded-lg border px-4 py-3">
          <div className="min-w-0 space-y-0.5">
            <p className="font-medium text-sm">Bring what this Mac has</p>
            <Muted size="xs">
              Projects, vault, settings and sessions, in one go. This Mac keeps everything.
            </Muted>
          </div>
          <Button size="sm" variant="outline" onClick={props.onMove}>
            Move this Mac
          </Button>
        </div>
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
              // One whose steps all wait for an earlier part has nothing to do yet.
              onToggle={
                group.steps.some((step) => step.state !== 'waits')
                  ? () => setPicked(open ? 'none' : group.id)
                  : undefined
              }
            >
              <SetupGroup
                id={group.id}
                machine={name}
                steps={group.steps}
                terminal={setup?.terminal ?? ''}
                looking={looking}
                onLook={lookFor(group.id)}
                onMove={props.onMove}
              />
            </StepSection>
          );
        })}
      </ol>
    </MachinePage>
  );
}
