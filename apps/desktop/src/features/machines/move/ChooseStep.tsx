import type { MachineMovePart, ProjectRow } from '@mesa/core';
import { useEffect, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { usePlace } from '@/lib/place/usePlace';
import { MachinePage } from '../dialog/MachinePage';
import { NO_ANSWER } from '../machineWords';
import { MoveBar } from './MoveBar';
import { MoveGroup } from './MoveGroup';
import { MoveTick } from './MoveTick';
import { idOf } from './moveText';

const REST: readonly (readonly [MachineMovePart, title: string, line: string])[] = [
  ['vault', 'Vault', 'Notes, decisions and memory'],
  ['settings', 'Settings', 'With prompts, skills, bots and automations'],
  ['sessions', 'Sessions', 'Those that are not running, with their chats'],
];

/** The projects and the other parts, all of them ticked at first. */
export function ChooseStep(props: {
  name: string;
  /** What was chosen before. */
  choice: MachineMoveChoice | undefined;
  onBack: () => void;
  onNext: (choice: MachineMoveChoice) => void;
}) {
  const { mac } = usePlace();
  const [read, setRead] = useState<{ projects: ProjectRow[]; error?: string }>();
  const [projects, setProjects] = useState(props.choice?.projects);
  const [without, setWithout] = useState(props.choice?.without ?? []);
  useEffect(() => {
    void mac
      ?.call('projects.list')
      .catch(() => undefined)
      .then((answer) =>
        setRead(
          answer?.ok
            ? { projects: answer.data }
            : { projects: [], error: answer?.error.message ?? NO_ANSWER },
        ),
      );
  }, [mac]);
  const all = read?.projects ?? [];
  const picked = all.map(({ name }) => name).filter((name) => projects?.includes(name) ?? true);
  const flip = <T,>(list: readonly T[], one: T, on: boolean) =>
    on ? [...list, one] : list.filter((each) => each !== one);
  return (
    <MachinePage
      title={`Move this Mac to ${props.name}`}
      line="Mesa copies what you choose, so you go on there with the same things."
      foot={
        <div className="flex justify-end gap-2">
          <Button variant="outline" onClick={props.onBack}>
            Previous
          </Button>
          <Button
            disabled={!read || !!read.error || (!picked.length && without.length === REST.length)}
            onClick={() =>
              props.onNext({ projects: picked, without, take: props.choice?.take ?? [] })
            }
          >
            Check what goes
          </Button>
        </div>
      }
    >
      <MoveBar at={1} />
      <ErrorLine>{read?.error}</ErrorLine>
      {!read && <Working>Reading your projects.</Working>}
      {all.length > 0 && (
        <MoveGroup title="Projects">
          {all.map(({ name, path }) => (
            <MoveTick
              key={name}
              id={idOf(name)}
              title={name}
              line={path}
              on={picked.includes(name)}
              onChange={(on) => setProjects(flip(picked, name, on))}
            />
          ))}
        </MoveGroup>
      )}
      <MoveGroup title="Everything else">
        {REST.map(([part, title, line]) => (
          <MoveTick
            key={part}
            id={`move-part-${part}`}
            title={title}
            line={line}
            on={!without.includes(part)}
            onChange={(on) => setWithout(flip(without, part, !on))}
          />
        ))}
      </MoveGroup>
    </MachinePage>
  );
}
