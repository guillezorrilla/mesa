import type { JoinedLibrary } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { Building2, LogOut, UserPlus } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { ExternalLink } from '@/components/ExternalLink';
import { Button } from '@/components/ui/button';
import { InviteText } from '@/features/library/InviteText';
import { LibraryAlerts } from '@/features/library/LibraryAlerts';
import { approvedWords } from '@/features/library/libraryWords';
import { useAct } from '@/lib/useAct';
import { useRun } from '@/lib/useCommand';
import { SetBy } from '../SetBy';
import { SettingRow } from '../SettingRow';

/** The library this profile is in: what it has, what is wrong with it, inviting, and leaving. */
export function JoinedLibraryRows(props: { library: JoinedLibrary; onChanged: () => void }) {
  const { library } = props;
  const { version, name } = library;
  const held = library.company === 'this-profile' && !library.waiting;
  const run = useRun();
  const { acting, act } = useAct();
  const [invited, setInvited] = useState<{ link: string; access: string }>();
  const [leaving, setLeaving] = useState(false);
  const look = () =>
    act(async () => {
      if (await run('library.take')) props.onChanged();
      return undefined;
    });
  return (
    <>
      <LibraryAlerts library={library} />
      <SettingRow
        icon={Building2}
        title={name}
        description={`You joined ${timeAgo(library.joinedAt, Date.now())}. ${library.skills.length} ${library.skills.length === 1 ? 'skill' : 'skills'}, checked ${timeAgo(library.checkedAt, Date.now())}.`}
        keywords="library company skills version"
        control={
          <Button size="sm" variant="outline" disabled={acting} onClick={() => void look()}>
            Look now
          </Button>
        }
      >
        <p className="break-words text-xs text-muted-foreground">
          Version {version.number}: {version.title}
          {version.author && `, from ${version.author}`}, {approvedWords(library, version)}.{' '}
          <ExternalLink href={version.url ?? library.url}>
            {version.url ? 'Pull request' : 'Open the repository'}
          </ExternalLink>
        </p>
      </SettingRow>
      {library.way === 'pull-requests' && (
        <SettingRow
          icon={UserPlus}
          title="Invite someone"
          description="They can read everything in the library."
          keywords="library invitation link"
          control={
            <Button
              size="sm"
              variant="outline"
              disabled={acting}
              onClick={() =>
                void act(async () => {
                  setInvited(await run('library.invite'));
                  return undefined;
                })
              }
            >
              Invite...
            </Button>
          }
        />
      )}
      <SettingRow
        icon={LogOut}
        title={`Leave ${name}`}
        description={
          held
            ? 'Your company put this profile in its library, and it stays there.'
            : 'Its skills are off on this Mac. What you proposed stays.'
        }
        keywords="library leave"
        control={
          held ? (
            <SetBy value="Always in" />
          ) : (
            <Button size="sm" variant="outline" onClick={() => setLeaving(true)}>
              Leave...
            </Button>
          )
        }
      />
      {invited && (
        <ActionDialog
          testId="library-invite"
          title={`Invite someone to ${name}`}
          description={`Access is given on ${library.host}, and the link brings them in.`}
          size="wide"
          finished
          submit={{ label: 'Done', testId: 'library-invite-done', disabled: false }}
          onSubmit={() => setInvited(undefined)}
          onCancel={() => setInvited(undefined)}
        >
          <InviteText {...invited} host={library.host} />
        </ActionDialog>
      )}
      {leaving && (
        <ActionDialog
          testId="library-leave"
          title={`Leave ${name}?`}
          description="Its skills are no longer in your projects. You can join again with an invitation."
          submit={{
            label: 'Leave',
            testId: 'library-leave-yes',
            disabled: acting,
            variant: 'destructive',
          }}
          onSubmit={() =>
            void act(async () => {
              const left = await run('library.leave');
              if (!left) return undefined;
              setLeaving(false);
              props.onChanged();
              return undefined;
            })
          }
          onCancel={() => setLeaving(false)}
        />
      )}
    </>
  );
}
