import { useCallback, useEffect, useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { CopyField } from '@/components/controls/CopyField';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { usePlace } from '@/lib/place/usePlace';
import { sshLines } from '../guide/sshLines';
import { RulesNotice } from '../RulesNote';
import type { PageProps } from './MachineDialog';
import { MachinePage } from './MachinePage';
import { useAddMachine } from './useAddMachine';

const LINES = sshLines({
  alias: 'my-machine',
  host: 'the address of the machine',
  user: 'your user there',
  key: '~/.ssh/your-key',
});

/** A machine from the person's SSH config: a name in it, and the profile there. */
export function PickPage({ onView }: PageProps) {
  const { mac, known } = usePlace();
  const { adding, error, add } = useAddMachine((name) => onView({ view: 'setup', name }));
  const [hosts, setHosts] = useState<string[]>();
  const [picked, setPicked] = useState<string>();
  const [profile, setProfile] = useState('default');
  const [lines, setLines] = useState(false);
  const readHosts = useCallback(async () => {
    const read = await mac?.call('machines.hosts').catch(() => undefined);
    setHosts(read?.ok ? read.data : []);
  }, [mac]);
  useEffect(() => void readHosts(), [readHosts]);

  const taken = known?.machines.map((machine) => machine.name) ?? [];
  const free = hosts?.filter((host) => !taken.includes(host)) ?? [];
  const alias = picked ?? free[0];
  return (
    <MachinePage
      title="Use my SSH config"
      line="Pick it by its name in your SSH config, ~/.ssh/config. Mesa reads that file and never changes it."
      onBack={() => onView({ view: 'start' })}
      foot={
        <>
          <RulesNotice company={known?.company} />
          <ErrorLine>{error}</ErrorLine>
          <div className="flex items-center justify-between gap-2">
            <Button variant="link" className="px-0" onClick={() => onView({ view: 'guide' })}>
              Guide me instead
            </Button>
            <Button
              data-testid="submit-machine"
              disabled={adding || !alias || !profile.trim()}
              onClick={() => alias && void add(alias, profile.trim())}
            >
              {adding ? 'Adding' : `Add ${alias ?? 'machine'}`}
            </Button>
          </div>
        </>
      }
    >
      {free.length > 0 && (
        <>
          <ChoiceCards
            label="Machine"
            value={alias}
            choices={free.map((name) => [name, name] as const)}
            onChange={setPicked}
          />
          <div className="space-y-1.5">
            <Label htmlFor="machine-profile">Profile on the machine</Label>
            <Input
              id="machine-profile"
              value={profile}
              onChange={(event) => setProfile(event.target.value)}
            />
          </div>
          {!lines && (
            <Button size="sm" variant="outline" onClick={() => setLines(true)}>
              My machine is not here
            </Button>
          )}
        </>
      )}
      {hosts && (lines || !free.length) && (
        <div className="space-y-2">
          <Muted>
            {free.length || !hosts.length
              ? 'Add these lines to ~/.ssh/config with your own values. The name after Host then shows here.'
              : 'Every name in your SSH config is added. For another machine, add these lines first.'}
          </Muted>
          <CopyField multiline value={LINES} />
          <Button size="sm" variant="outline" onClick={() => void readHosts()}>
            Read my SSH config again
          </Button>
        </div>
      )}
    </MachinePage>
  );
}
