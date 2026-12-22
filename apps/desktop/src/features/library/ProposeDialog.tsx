import type { JoinedLibrary } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/useAct';
import { useCall } from '@/lib/useCommand';
import { LibraryChange } from './LibraryChange';
import { useOwnCopyDiff } from './useOwnCopyDiff';

/** The exact difference of an own copy, why it is better, and then its pull request. */
export function ProposeDialog(props: {
  library: JoinedLibrary;
  skill: string;
  onClose: () => void;
  onSent: () => void;
}) {
  const { library, skill } = props;
  const call = useCall();
  const { acting, act } = useAct();
  const { diff, error, setError, again } = useOwnCopyDiff(skill);
  const [title, setTitle] = useState('');
  const [why, setWhy] = useState('');
  const [sent, setSent] = useState<{ number: number; url: string }>();
  if (sent)
    return (
      <ActionDialog
        testId="library-sent"
        title={`Pull request ${sent.number} is open`}
        description={`When it is approved and merged there, everyone at ${library.name} gets it. This Mac goes on with your version.`}
        finished
        submit={{ label: 'Done', testId: 'library-sent-done', disabled: false }}
        onSubmit={props.onClose}
        onCancel={props.onClose}
      >
        <ExternalLink href={sent.url}>{sent.url}</ExternalLink>
      </ActionDialog>
    );
  const send = () =>
    act(async () => {
      if (!diff) return undefined;
      setError(undefined);
      const result = await call('library.propose', { skill, seen: diff.id, title, why });
      if (result.ok) {
        setSent(result.data);
        props.onSent();
      } else {
        setError(result.error.message);
        // What was read may have changed since: it is shown again before it can be sent.
        await again();
      }
      return undefined;
    });
  return (
    <ActionDialog
      testId="library-propose"
      title={`Propose this to ${library.name}?`}
      description="It opens a pull request. Your change, your reason and your name are sent, and nothing else leaves this Mac."
      size="list"
      note="Whoever can open the library can read it, for good."
      submit={{
        label: acting ? 'Sending...' : 'Open the pull request',
        testId: 'library-propose-send',
        disabled: acting || !why.trim() || !diff || diff.files.length === 0,
      }}
      onSubmit={() => void send()}
      onCancel={props.onClose}
    >
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      {diff?.behind && (
        <p className="text-sm text-state-waiting">
          {library.name} changed this skill after you made your copy. Yours would take that out
          again.
        </p>
      )}
      {diff ? <LibraryChange files={diff.files} /> : !error && <Muted>Comparing...</Muted>}
      <div className="grid gap-1.5">
        <Label htmlFor="library-title">What it changes, in one line</Label>
        <Input
          id="library-title"
          maxLength={100}
          placeholder={`Change ${skill}`}
          value={title}
          onChange={(event) => setTitle(event.target.value)}
        />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor="library-why">Why is it better?</Label>
        <Textarea
          id="library-why"
          rows={3}
          value={why}
          onChange={(event) => setWhy(event.target.value)}
        />
      </div>
    </ActionDialog>
  );
}
