import type { LibraryDecided } from '@mesa/core';
import { isLibraryInvitation } from '@mesa/core/browser';
import { Building2, Mail } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { JoinLibraryDialog } from '@/features/library/JoinLibraryDialog';
import { WaitingAlert } from '@/features/library/LibraryAlerts';
import { StartLibraryDialog } from '@/features/library/StartLibraryDialog';
import { SettingRow } from '../SettingRow';

/** Before a library is joined: open an invitation, or start one, where the company leaves that open. */
export function NoLibrary(props: { decided: LibraryDecided; onChanged: () => void }) {
  const { company, waiting } = props.decided;
  const [pasted, setPasted] = useState('');
  const [invitation, setInvitation] = useState<string>();
  const [starting, setStarting] = useState(false);
  if (company === 'off') return <Muted>Your company turned shared skills off on this Mac.</Muted>;
  if (company === 'this-profile') return <WaitingAlert why={waiting} />;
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
