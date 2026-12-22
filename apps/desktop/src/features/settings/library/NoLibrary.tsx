import type { LibraryDecided } from '@mesa/core';
import { isLibraryInvitation } from '@mesa/core/browser';
import { Building2, Mail, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { JoinLibraryDialog } from '@/features/library/JoinLibraryDialog';
import { StartLibraryDialog } from '@/features/library/StartLibraryDialog';
import { useAct } from '@/lib/useAct';
import { useRun } from '@/lib/useCommand';
import { SetBy } from '../SetBy';
import { SettingRow } from '../SettingRow';

/** Before a library is joined: open an invitation, or start one, where the company leaves that open. */
export function NoLibrary(props: { decided: LibraryDecided; onChanged: () => void }) {
  const { company, waiting } = props.decided;
  const [pasted, setPasted] = useState('');
  const [invitation, setInvitation] = useState<string>();
  const [starting, setStarting] = useState(false);
  const run = useRun();
  const { acting, act } = useAct();
  // Rows, as a section without one hides itself.
  if (company === 'off')
    return (
      <SettingRow
        icon={Building2}
        title="Shared skills are off"
        description="Your company turned them off on this Mac."
        keywords="library company"
        control={<SetBy value="Off" />}
      />
    );
  if (company === 'this-profile')
    return (
      <SettingRow
        icon={TriangleAlert}
        iconClassName="text-state-waiting"
        title="This profile is not in your company's library yet"
        description={waiting}
        keywords="library company skills"
        control={
          <Button
            size="sm"
            variant="outline"
            disabled={acting}
            onClick={() =>
              void act(async () => {
                if (await run('library.take')) props.onChanged();
                return undefined;
              })
            }
          >
            Look now
          </Button>
        }
      />
    );
  return (
    <>
      <SettingRow
        icon={Mail}
        title="Join your company"
        description="Paste the invitation you were sent. You will see whose it is first."
        htmlFor="library-invitation-pasted"
        keywords="library invitation company skills"
      >
        <form
          className="flex gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            setInvitation(pasted.trim());
          }}
        >
          <Input
            id="library-invitation-pasted"
            autoComplete="off"
            spellCheck={false}
            placeholder="mesa://library#..."
            value={pasted}
            onChange={(event) => setPasted(event.target.value)}
          />
          <Button type="submit" variant="outline" disabled={!isLibraryInvitation(pasted.trim())}>
            Open
          </Button>
        </form>
      </SettingRow>
      {!company && (
        <SettingRow
          icon={Building2}
          title="Start a library"
          description="A private repository on GitHub or Bitbucket, whose skills reach every colleague you invite."
          keywords="library company start github bitbucket"
          control={
            <Button size="sm" variant="outline" onClick={() => setStarting(true)}>
              Start...
            </Button>
          }
        />
      )}
      {invitation && (
        <JoinLibraryDialog
          invitation={invitation}
          onCancel={() => setInvitation(undefined)}
          onJoined={() => {
            setInvitation(undefined);
            props.onChanged();
          }}
        />
      )}
      {starting && (
        <StartLibraryDialog
          onClose={() => {
            setStarting(false);
            props.onChanged();
          }}
        />
      )}
    </>
  );
}
