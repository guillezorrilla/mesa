import type { LibraryHost, StartedLibrary } from '@mesa/core';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { BITBUCKET_NEEDS } from '../libraryWords';
import { InviteText } from './InviteText';

const HOSTS = [
  ['GitHub', 'GitHub'],
  ['Bitbucket', 'Bitbucket'],
] as const;

/** Starts a company's library: a private repository at its host, then the invitation to send. */
export function StartLibraryDialog(props: { onClose: () => void }) {
  const call = useCall();
  const { acting, act } = useAct();
  const [host, setHost] = useState<LibraryHost>('GitHub');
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
        size="medium"
        finished
        submit={{ label: 'Done', testId: 'library-started-done', disabled: false }}
        onSubmit={props.onClose}
        onCancel={props.onClose}
      >
        {started.state.asksApproval === false && (
          <p role="alert" className="text-sm text-state-waiting">
            {started.host} does not ask for an approval there, so one person alone can change a
            skill on every Mac. {started.approvalRule} Settings shows this until it is so.
            {started.said && ` It said: ${started.said}`}
          </p>
        )}
        <InviteText link={started.invitation} access={started.access} host={started.host} />
      </ActionDialog>
    );
  const start = () =>
    act(async () => {
      setError(undefined);
      const result = await call('library.start', {
        company: company.trim(),
        name: name.trim(),
        host,
      });
      if (result.ok) setStarted(result.data);
      else setError(result.error.message);
      return undefined;
    });
  return (
    <ActionDialog
      testId="library-start"
      title="Start a library for your company"
      description={`Mesa makes a private repository on ${host}, called mesa-library. Your colleagues get the skills in it.`}
      size="medium"
      note={
        host === 'GitHub'
          ? 'Mesa asks GitHub to require one approval.'
          : `${BITBUCKET_NEEDS} Mesa cannot set the approval on Bitbucket. It says what to set there.`
      }
      submit={{
        label: acting ? 'Starting...' : 'Start the library',
        testId: 'library-start-yes',
        disabled: acting || !company.trim() || !name.trim(),
      }}
      onSubmit={() => void start()}
      onCancel={props.onClose}
    >
      <SegmentedControl label="Where" options={HOSTS} value={host} onChange={setHost} wide />
      <div className="grid gap-1.5">
        <Label htmlFor="library-company">
          {host === 'GitHub' ? 'Your company on GitHub' : 'Your workspace on Bitbucket'}
        </Label>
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
      <ErrorLine className="break-words">{error}</ErrorLine>
    </ActionDialog>
  );
}
