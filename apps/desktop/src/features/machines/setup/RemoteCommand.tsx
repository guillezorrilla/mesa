import { Muted } from '@/components/text/Muted';
import { Command } from '../guide/GuideSteps';

/** `commands` run on the machine, as one line for a terminal on this Mac. */
export function RemoteCommand(props: {
  machine: string;
  /** What opens a terminal there. */
  terminal: string;
  commands: readonly string[];
}) {
  const { machine, terminal, commands } = props;
  return (
    <div className="space-y-1">
      <Command value={`${terminal} '${commands.join(' && ').replaceAll("'", "'\\''")}'`} />
      <Muted size="xs">
        Is that window still signed in to {machine}? Type exit there first: this is for your Mac.
      </Muted>
    </div>
  );
}
