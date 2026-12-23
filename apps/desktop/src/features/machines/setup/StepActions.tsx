import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useStep } from './useStep';

export type StepProps = { machine: string; onDone: () => Promise<void> };

/** The services that open its sessions again after a restart. */
export function OpenAgain({ machine, onDone }: StepProps) {
  const { acting, error, run } = useStep(onDone);
  return (
    <>
      <Button
        size="sm"
        variant="outline"
        className="w-fit"
        disabled={acting}
        onClick={() => run((mac) => mac.call('machines.restart', { name: machine }))}
      >
        {acting ? 'Adding the services' : 'Add the services'}
      </Button>
      <ErrorLine>{error}</ErrorLine>
    </>
  );
}

/** A project by its git address, cloned there with the machine's own access. */
export function AddProject({ machine, onDone }: StepProps) {
  const { acting, error, run } = useStep(onDone);
  const [url, setUrl] = useState('');
  return (
    <form
      className="space-y-1.5"
      onSubmit={(event) => {
        event.preventDefault();
        if (url.trim())
          run((mac) => mac.call('machines.clone', { name: machine, url: url.trim() }));
      }}
    >
      <Label htmlFor="setup-project">Git address</Label>
      <div className="flex gap-2">
        <Input
          id="setup-project"
          value={url}
          placeholder="https://github.com/lantern/cove.git"
          spellCheck={false}
          autoComplete="off"
          onChange={(event) => setUrl(event.target.value)}
        />
        <Button type="submit" variant="outline" disabled={acting || !url.trim()}>
          {acting ? 'Cloning' : 'Clone it'}
        </Button>
      </div>
      <ErrorLine>{error}</ErrorLine>
    </form>
  );
}

/** This Mac's copy of the vault, to read. */
export function MakeCopy({ machine, onDone }: StepProps) {
  const { acting, error, run } = useStep(onDone);
  return (
    <>
      <Button
        size="sm"
        variant="outline"
        className="w-fit"
        disabled={acting}
        onClick={() => run((mac) => mac.call('machines.vault.sync', { name: machine }))}
      >
        {acting ? 'Copying' : 'Make the copy'}
      </Button>
      <ErrorLine>{error}</ErrorLine>
    </>
  );
}
