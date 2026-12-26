import type { DoctorReport } from '@mesa/core';
import {
  CircleArrowUp,
  FolderInput,
  Plus,
  RefreshCw,
  Server,
  Settings2,
  UserRound,
} from 'lucide-react';
import { type RefObject, useState } from 'react';
import { MenuChoice, MenuRow } from '@/components/controls/MenuRow';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { MachineState } from '@/features/machines/MachineState';
import { PlacesMenu } from '@/features/machines/PlacesMenu';
import { describeUpdate, useUpdate } from '@/features/update/useUpdate';
import { usePlace } from '@/lib/place/usePlace';
import { MoveProjectsDialog } from './move/MoveProjectsDialog';
import { NewProfileDialog } from './NewProfileDialog';
import { ProfileSummary } from './ProfileSummary';
import { useProfiles } from './useProfiles';

/**
 * The profile button and its popover: the profile summary, what the window shows (this Mac or a
 * machine), the profiles to switch to, updates, and Settings. The button names the shown machine
 * and how its connection is, or the profile once there is more than one. `ref` is the popover's
 * `details`, so the command palette can open it.
 */
export function ProfileMenu(props: {
  ref: RefObject<HTMLDetailsElement | null>;
  doctor: DoctorReport | undefined;
  onSettings: () => void;
}) {
  const { status, busy, check } = useUpdate();
  const { profiles, refresh, switchTo } = useProfiles();
  const [creating, setCreating] = useState(false);
  const [moving, setMoving] = useState(false);
  const { machine, status: connection, refreshKnown } = usePlace();
  const current = profiles?.find((profile) => profile.current)?.name;
  const close = () => {
    if (props.ref.current) props.ref.current.open = false;
  };
  return (
    // Read again on each open: Settings may have renamed or removed one meanwhile.
    <details
      ref={props.ref}
      className="relative shrink-0"
      onToggle={(event) =>
        event.currentTarget.open && void Promise.all([refresh(), refreshKnown()])
      }
    >
      <summary
        aria-label="Profile settings"
        className="flex h-8 min-w-8 cursor-pointer items-center justify-center gap-1.5 rounded-full border bg-card px-2 text-sm hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
      >
        {machine ? (
          <Server aria-hidden className="size-4" />
        ) : (
          <UserRound aria-hidden className="size-4" />
        )}
        {machine && connection && (
          <span data-testid="profile-button-machine" className="flex items-center gap-2 text-xs">
            <span className="max-w-28 truncate">{machine}</span>
            <MachineState status={connection} />
          </span>
        )}
        {!machine && profiles && profiles.length > 1 && current && (
          <span data-testid="profile-button-name" className="max-w-28 truncate text-xs">
            {current}
          </span>
        )}
      </summary>
      <div
        data-tauri-drag-region="false"
        className="absolute right-0 z-50 mt-2 w-64 select-text space-y-3 rounded-lg border bg-popover p-3 shadow-lg"
      >
        <ProfileSummary doctor={props.doctor} />
        <PlacesMenu onChosen={close} />
        {/* Another profile is another launch of the app, on this Mac. */}
        {!machine && profiles?.length ? (
          <section aria-label="Profiles" className="space-y-1 border-t pt-2">
            <SectionLabel className="px-2">Profiles</SectionLabel>
            {profiles.map((profile) => (
              <MenuChoice
                key={profile.name}
                data-testid="profile-choice"
                current={profile.current}
                disabled={profile.current}
                onClick={() => {
                  close();
                  void switchTo(profile.name);
                }}
              >
                <span className="truncate">{profile.name}</span>
              </MenuChoice>
            ))}
            <MenuRow
              data-testid="new-profile"
              onClick={() => {
                close();
                setCreating(true);
              }}
            >
              <Plus aria-hidden className="size-4" /> New profile
            </MenuRow>
            <MenuRow
              data-testid="move-projects-entry"
              onClick={() => {
                close();
                setMoving(true);
              }}
            >
              <FolderInput aria-hidden className="size-4" /> Move projects
            </MenuRow>
          </section>
        ) : null}
        {status?.phase === 'ready' && (
          <MenuRow
            data-testid="update-ready-entry"
            onClick={() => {
              close();
              void check();
            }}
          >
            <CircleArrowUp aria-hidden className="size-4 text-ring" /> Update ready: v
            {status.version}
          </MenuRow>
        )}
        <MenuRow
          data-testid="check-for-updates"
          disabled={busy}
          onClick={() => {
            close();
            void check();
          }}
        >
          <RefreshCw aria-hidden className={busy ? 'size-4 animate-spin' : 'size-4'} /> Check for
          updates
        </MenuRow>
        {status && status.phase !== 'idle' && status.phase !== 'ready' && (
          <p data-testid="update-status" className="px-2 text-xs text-muted-foreground">
            {describeUpdate(status)}
          </p>
        )}
        <MenuRow
          data-testid="open-settings"
          onClick={() => {
            close();
            props.onSettings();
          }}
        >
          <Settings2 aria-hidden className="size-4" /> Settings
        </MenuRow>
      </div>
      {moving && <MoveProjectsDialog onClose={() => setMoving(false)} />}
      {creating && (
        <NewProfileDialog
          current={current ?? 'this profile'}
          taken={profiles?.map((profile) => profile.name) ?? []}
          onCancel={() => setCreating(false)}
          onCreated={switchTo}
        />
      )}
    </details>
  );
}
