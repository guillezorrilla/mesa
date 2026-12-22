import type { StartedLibrary } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useAct } from '@/lib/useAct';
import { useCall } from '@/lib/useCommand';
import { InviteText } from './InviteText';

/** Starts a company's library: a private repository on GitHub, then the invitation to send. */
export function StartLibraryDialog(props: { onClose: () => void }) {
  const call = useCall();
  const { acting, act } = useAct();
  const [company, setCompany] = useState('');
  const [name, setName] = useState('');
  const [error, setError] = useState<string>();
  const [started, setStarted] = useState<StartedLibrary>();
  if (started)
    return (
      <ActionDialog
        testId="library-started"
        title="Your library is ready"
        description={`It is the private repository ${started.repository}. A change is a pull request there, and what is merged reaches every Mac by itself.`}
        size="wide"
        finished
        submit={{ label: 'Done', testId: 'library-started-done', disabled: false }}
        onSubmit={props.onClose}
        onCancel={props.onClose}
      >
        {started.state.asksApproval === false && (
          <p role="alert" className="text-sm text-state-waiting">
            GitHub does not ask for an approval there, so one person alone can change a skill on
            every Mac. Settings shows this until there is a rule.
            {started.said && ` It said: ${started.said}`}
          </p>
        )}
        <InviteText
          link={started.invitation}
          access={`https://${started.repository}/settings/access`}
        />
      </ActionDialog>
    );
  const start = () =>
    act(async () => {
      setError(undefined);
      const result = await call('library.start', { company: company.trim(), name: name.trim() });
      if (result.ok) setStarted(result.data);
      else setError(result.error.message);
      return undefined;
    });
  return (
    <ActionDialog
      testId="library-start"
      title="Start a library for your company"
      description="Mesa makes a private repository on GitHub, called mesa-library. Your colleagues get the skills in it."
      size="wide"
      note="Mesa asks GitHub to require one approval."
      submit={{
        label: acting ? 'Starting...' : 'Start the library',
        testId: 'library-start-yes',
        disabled: acting || !company.trim() || !name.trim(),
      }}
      onSubmit={() => void start()}
      onCancel={props.onClose}
    >
      <div className="grid gap-1.5">
        <Label htmlFor="library-company">Your company on GitHub</Label>
        <Input
          id="library-company"
          autoComplete="off"
          spellCheck={false}
          placeholder="lantern-cove"
          value={company}
          onChange={(event) => setCompany(event.target.value)}
        />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor="library-name">Its name, as people read it</Label>
        <Input
          id="library-name"
          autoComplete="off"
          maxLength={60}
          placeholder="Lantern Cove"
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
      </div>
      {error && (
        <p role="alert" className="break-words text-sm text-destructive">
          {error}
        </p>
      )}
    </ActionDialog>
  );
}
