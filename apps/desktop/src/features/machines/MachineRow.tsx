import type { Machine, MachineRemoved } from '@mesa/core';
import { MoreHorizontal, Server } from 'lucide-react';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { SettingRow } from '@/features/settings/SettingRow';
import type { Place } from '@/lib/place/usePlace';
import { CLOUDS } from './cloud/clouds';
import { DeleteAsk } from './cloud/DeleteAsk';
import { MachineAccounts } from './code/MachineAccounts';
import { MachineState } from './MachineState';
import { RulesNote } from './RulesNote';
import { TestResult } from './TestResult';
import { useMachineActs } from './useMachineActs';
import { VaultCopyNote } from './VaultCopyNote';

const wayOf = ({ address, alias, name, cloud, profile }: Machine) => {
  const at = cloud && CLOUDS[cloud.id];
  if (cloud?.at)
    return `${cloud.now ?? `Not finished at ${at?.short}`}. It may cost money until you delete it.`;
  if (at) return `${at.name}, kept until you delete it. Profile ${profile}`;
  const way = address ?? (alias === name ? 'In your SSH config' : `${alias} in your SSH config`);
  return `${way}. Profile ${profile}`;
};

/** One machine of the list: how it is reached, and what can be done with it. */
export function MachineRow(props: {
  machine: Machine;
  /** What the window shows, which this row can change. */
  place: Place;
  /** This Mac's work was copied to it. */
  copied: boolean;
  /** Closes the settings, before the window shows something else. */
  onOpen: () => void;
  onRemoved: (gone: MachineRemoved) => void;
  /** It is gone at its cloud, with what Mesa says of it. */
  onDeleted: (message: string) => void;
}) {
  const { machine, place } = props;
  const { name } = machine;
  const cloud = machine.cloud && CLOUDS[machine.cloud.id];
  const { acting, doing, tried, ...acts } = useMachineActs(name, place, props.onRemoved);
  const [asking, setAsking] = useState<'remove' | 'delete' | 'accounts'>();
  const unfinished = Boolean(machine.cloud?.at);
  /** What the red button does: Mesa deletes only a machine it made. */
  const ends = cloud ? 'delete' : 'remove';
  const shown = place.machine === name;
  /** Another act takes the question away. */
  const act = (run: () => void) => () => {
    setAsking(undefined);
    run();
  };
  const opens = (open: (name: string) => void) => () => {
    props.onOpen();
    open(name);
  };
  return (
    <SettingRow
      icon={Server}
      title={name}
      description={wayOf(machine)}
      keywords="machine server ssh linux remote"
      control={
        <span className="flex items-center gap-1">
          {shown && place.status && (
            <span className="mr-2">
              <MachineState status={place.status} />
            </span>
          )}
          {!shown && (
            <Button
              size="sm"
              variant="ghost"
              aria-label={`${unfinished ? 'Go on with' : 'Open'} ${name}`}
              onClick={opens((of) =>
                unfinished && cloud ? place.finish(of, cloud.id) : place.show(of),
              )}
            >
              {unfinished ? 'Go on' : 'Open'}
            </Button>
          )}
          {shown && !place.live && (
            <Button
              size="sm"
              variant="ghost"
              disabled={place.status?.state !== 'away'}
              onClick={place.connect}
            >
              Connect
            </Button>
          )}
          <Button
            size="sm"
            variant="ghost"
            className="text-destructive"
            disabled={acting}
            aria-expanded={asking === ends}
            aria-label={`${cloud ? 'Delete' : 'Remove'} ${name}`}
            onClick={() => setAsking(asking === ends ? undefined : ends)}
          >
            {cloud ? 'Delete' : 'Remove'}
          </Button>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                size="icon-sm"
                variant="ghost"
                disabled={acting}
                aria-label={`${name} actions`}
                title={`${name} actions`}
              >
                <MoreHorizontal aria-hidden />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              {!unfinished && (
                <>
                  <DropdownMenuItem onSelect={opens(place.work)}>
                    Agents and your work
                  </DropdownMenuItem>
                  <DropdownMenuItem onSelect={opens(place.code)}>
                    Connect your code
                  </DropdownMenuItem>
                  <DropdownMenuItem onSelect={() => setAsking('accounts')}>
                    Accounts of its projects
                  </DropdownMenuItem>
                  <DropdownMenuItem onSelect={act(acts.test)}>Test the connection</DropdownMenuItem>
                </>
              )}
              {cloud && (
                <>
                  {cloud.gateway ? (
                    <DropdownMenuItem onSelect={act(() => acts.signIn(cloud.id))}>
                      Sign in to {cloud.short} again
                    </DropdownMenuItem>
                  ) : (
                    machine.cloud?.at !== 'network' &&
                    machine.cloud?.at !== 'create' && (
                      <DropdownMenuItem onSelect={act(acts.letIn)}>
                        Let this Mac in again
                      </DropdownMenuItem>
                    )
                  )}
                  <DropdownMenuItem onSelect={() => setAsking('remove')}>
                    Forget it without deleting
                  </DropdownMenuItem>
                </>
              )}
              {!machine.copy && !unfinished && (
                <DropdownMenuItem onSelect={act(acts.keepNotes)}>
                  Keep a copy of its notes here
                </DropdownMenuItem>
              )}
              {props.copied && (
                <DropdownMenuItem onSelect={opens(place.undo)}>Undo the copy</DropdownMenuItem>
              )}
            </DropdownMenuContent>
          </DropdownMenu>
        </span>
      }
    >
      {(machine.company || machine.copy || doing || tried || asking) && (
        <div className="space-y-2">
          <RulesNote company={machine.company} />
          <VaultCopyNote machine={name} copy={machine.copy} />
          {(doing === 'test' || tried?.test) && <TestResult test={tried?.test} />}
          {doing === 'copy' && <Working>Copying its notes, only for reading.</Working>}
          {doing === 'sign-in' && <Working>Finish in your browser.</Working>}
          {doing === 'let-in' && (
            <Working>
              Letting in this Mac's address. When {cloud?.short} asks in your browser, sign in
              there.
            </Working>
          )}
          {tried?.said && <Muted role="status">{tried.said}</Muted>}
          <ErrorLine>{tried?.error}</ErrorLine>
          {asking === 'accounts' && (
            <MachineAccounts name={name} onClose={() => setAsking(undefined)} />
          )}
          {asking === 'delete' && cloud && (
            <DeleteAsk
              name={name}
              cloud={cloud}
              place={place}
              onKeep={() => setAsking(undefined)}
              onGone={props.onDeleted}
            />
          )}
          {asking === 'remove' && (
            <div className="space-y-2 text-sm">
              <p>
                Mesa forgets it{machine.address && ', and deletes the key it made for it'}. The
                machine itself stays, with its sessions, notes and sign-ins, and so does a copy of
                its notes here.{' '}
                {cloud
                  ? `It goes on costing money, and then you can delete it only at ${cloud.short}.`
                  : 'One at a cloud goes on costing until you delete it there.'}
              </p>
              <div className="flex gap-2">
                <Button size="sm" variant="destructive" disabled={acting} onClick={acts.remove}>
                  {doing === 'remove' ? 'Removing' : 'Remove from Mesa'}
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  disabled={acting}
                  onClick={() => setAsking(undefined)}
                >
                  Keep it
                </Button>
              </div>
            </div>
          )}
        </div>
      )}
    </SettingRow>
  );
}
