import type { MachineTest } from '@mesa/core';
import { CircleCheck, TriangleAlert } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { CopyField } from '@/components/controls/CopyField';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useAct } from '@/lib/calls/useAct';
import { PlaceContext, THIS_MAC, usePlace } from '@/lib/place/usePlace';
import { RulesNotice } from './RulesNote';

const LINES = `Host my-machine
  HostName the address of the machine
  User your user there
  IdentityFile ~/.ssh/your-key`;

/**
 * Add machine, from the person's SSH config: a name in it, and the profile there. Once added it is
 * tried, and what failed is said with what to do. It is about this Mac, whatever the window shows.
 */
export function AddMachineDialog({ onClose }: { onClose: () => void }) {
  const { mac, known, refreshKnown, show } = usePlace();
  const { acting, act } = useAct();
  const [hosts, setHosts] = useState<string[]>();
  const [picked, setPicked] = useState<string>();
  const [profile, setProfile] = useState('default');
  const [lines, setLines] = useState(false);
  const [error, setError] = useState<string>();
  /** The machine once added, and how it did. */
  const [added, setAdded] = useState<{ name: string; test?: MachineTest }>();

  const readHosts = useCallback(async () => {
    const read = await mac?.call('machines.hosts').catch(() => undefined);
    setHosts(read?.ok ? read.data : []);
  }, [mac]);
  useEffect(() => void readHosts(), [readHosts]);

  const taken = known?.machines.map((machine) => machine.name) ?? [];
  const free = hosts?.filter((host) => !taken.includes(host));
  const alias = picked ?? free?.[0];
  const test = async (name: string) => {
    const tried = await mac?.call('machines.test', { name });
    if (tried?.ok) setAdded({ name, test: tried.data });
    else setError(tried?.error.message);
    return undefined;
  };
  const add = async () => {
    if (!mac || !alias) return undefined;
    setError(undefined);
    const made = await mac.call('machines.add', { alias, profile: profile.trim() });
    if (!made.ok) {
      setError(made.error.message);
      return undefined;
    }
    setAdded({ name: made.data.name });
    await refreshKnown();
    return test(made.data.name);
  };

  const ready = added?.test?.ok || added?.test?.step === 'version';
  const submit = added
    ? added.test && !ready
      ? { label: acting ? 'Testing' : 'Test again', run: () => void act(() => test(added.name)) }
      : {
          label: `Open ${added.name}`,
          run: () => {
            onClose();
            show(added.name);
          },
        }
    : { label: acting ? 'Adding' : `Add ${alias ?? 'machine'}`, run: () => void act(add) };
  return (
    <PlaceContext value={THIS_MAC}>
      <ActionDialog
        testId="add-machine-dialog"
        size="wide"
        title={added ? `${added.name} is added` : 'Add machine'}
        description={
          added
            ? 'Switch to it from the profile menu, at any time.'
            : 'Mesa runs on another computer, so its sessions go on while this Mac sleeps.'
        }
        cancel={added ? 'Close' : 'Cancel'}
        submit={{
          label: submit.label,
          testId: 'submit-machine',
          disabled: acting || (added ? !added.test && !error : !alias || !profile.trim()),
        }}
        onSubmit={submit.run}
        onCancel={onClose}
      >
        {added ? (
          <TestResult test={acting ? undefined : added.test} />
        ) : (
          <>
            {free && free.length > 0 && (
              <>
                <div className="space-y-1.5">
                  <div>
                    <p className="text-sm font-medium">Its name in your SSH config</p>
                    <Muted size="xs">Mesa reads ~/.ssh/config and never changes it.</Muted>
                  </div>
                  <ChoiceCards
                    label="Machine"
                    value={alias}
                    choices={free.map((name) => [name, name] as const)}
                    onChange={setPicked}
                  />
                </div>
                <div className="space-y-1.5">
                  <Label htmlFor="machine-profile">Profile on the machine</Label>
                  <Input
                    id="machine-profile"
                    value={profile}
                    onChange={(event) => setProfile(event.target.value)}
                  />
                </div>
              </>
            )}
            {free && !lines && free.length > 0 && (
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="justify-self-start"
                onClick={() => setLines(true)}
              >
                My machine is not here
              </Button>
            )}
            {free && (lines || !free.length) && (
              <div className="space-y-2">
                <p className="text-sm">
                  {free.length || !hosts?.length
                    ? 'Add these lines to ~/.ssh/config with your own values.'
                    : 'Every name in your SSH config is added. For another machine, add these lines to ~/.ssh/config with your own values.'}
                </p>
                <CopyField multiline value={LINES} />
                <Button type="button" size="sm" variant="outline" onClick={() => void readHosts()}>
                  Read my SSH config again
                </Button>
              </div>
            )}
            <RulesNotice company={known?.company} />
          </>
        )}
        <ErrorLine>{error}</ErrorLine>
      </ActionDialog>
    </PlaceContext>
  );
}

/** What a test found; nothing yet while it runs. */
export function TestResult({ test }: { test: MachineTest | undefined }) {
  if (!test) return <Muted role="status">Trying it.</Muted>;
  return (
    <p role="status" data-testid="machine-test" className="flex gap-2 text-sm">
      {test.ok ? (
        <CircleCheck aria-hidden className="mt-0.5 size-4 shrink-0 text-state-idle" />
      ) : (
        <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
      )}
      <span className="min-w-0 [overflow-wrap:anywhere]">{test.message}</span>
    </p>
  );
}
