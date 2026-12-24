import type { Machine, MachineTest } from '@mesa/core';
import { Plus, Server } from 'lucide-react';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';
import { useAct } from '@/lib/calls/useAct';
import { aboutMac, type Place, PlaceContext, usePlace } from '@/lib/place/usePlace';
import { askMac } from './askMac';
import { MachineState } from './MachineState';
import { RulesNote } from './RulesNote';
import { TestResult } from './TestResult';
import { VaultCopyNote } from './VaultCopyNote';

/** Settings > Machines: the list this Mac keeps, whatever the window shows. */
export function MachinesSettingsPanel({ onOpen }: { onOpen: () => void }) {
  const place = usePlace();
  const machines = place.known?.machines ?? [];
  return (
    <PlaceContext value={aboutMac(place)}>
      <SettingSection
        id="machines"
        title="Your machines"
        description="Mesa on another computer, reached over SSH. This list is kept on this Mac."
      >
        {machines.map((machine) => (
          <MachineRow key={machine.name} machine={machine} place={place} onOpen={onOpen} />
        ))}
        <SettingRow
          icon={Plus}
          title={machines.length ? 'Another machine' : 'No machine yet'}
          description="Its sessions go on while this Mac sleeps."
          keywords="machine server ssh linux remote"
          control={
            <Button
              size="sm"
              variant={machines.length ? 'outline' : 'default'}
              onClick={() => {
                onOpen();
                place.add();
              }}
            >
              Add machine
            </Button>
          }
        />
      </SettingSection>
    </PlaceContext>
  );
}

function MachineRow(props: { machine: Machine; place: Place; onOpen: () => void }) {
  const { machine, place } = props;
  const { mac } = place;
  const { acting, act } = useAct();
  const [asking, setAsking] = useState(false);
  const [tried, setTried] = useState<{ test?: MachineTest; error?: string }>();
  const shown = place.machine === machine.name;
  const test = async () => {
    setAsking(false);
    setTried({});
    const answer = await askMac(mac, 'machines.test', { name: machine.name });
    setTried(answer.ok ? { test: answer.data } : { error: answer.error.message });
    return undefined;
  };
  const remove = async () => {
    const gone = await askMac(mac, 'machines.remove', { name: machine.name });
    if (!gone.ok) {
      setTried({ error: gone.error.message });
      return undefined;
    }
    if (shown) place.show();
    await place.refreshKnown();
    return undefined;
  };
  return (
    <SettingRow
      icon={Server}
      title={machine.name}
      description={`${machine.alias === machine.name ? '' : `${machine.alias} in your SSH config. `}Profile ${machine.profile}`}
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
              aria-label={`Open ${machine.name}`}
              onClick={() => {
                props.onOpen();
                place.show(machine.name);
              }}
            >
              Open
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
            disabled={acting}
            aria-label={`Test ${machine.name}`}
            onClick={() => void act(test)}
          >
            Test
          </Button>
          <Button
            size="sm"
            variant="ghost"
            aria-label={`Setup of ${machine.name}`}
            onClick={() => {
              props.onOpen();
              place.setup(machine.name);
            }}
          >
            Setup
          </Button>
          <Button
            size="sm"
            variant="ghost"
            aria-label={`Move this Mac to ${machine.name}`}
            onClick={() => {
              props.onOpen();
              place.move(machine.name);
            }}
          >
            Move this Mac
          </Button>
          <Button
            size="sm"
            variant="ghost"
            className="text-destructive"
            disabled={acting}
            aria-expanded={asking}
            aria-label={`Remove ${machine.name}`}
            onClick={() => setAsking(!asking)}
          >
            Remove
          </Button>
        </span>
      }
    >
      {(machine.company || machine.copy || tried || asking) && (
        <div className="space-y-2">
          <RulesNote company={machine.company} />
          <VaultCopyNote machine={machine.name} copy={machine.copy} />
          {tried && !tried.error && <TestResult test={tried.test} />}
          <ErrorLine>{tried?.error}</ErrorLine>
          {asking && (
            <div className="flex items-center gap-3 text-sm">
              <p className="flex-1">
                Takes {machine.name} off this Mac's list. Its sessions, vault and sign-ins stay on
                the machine, and so does its copy here. Your SSH config is not changed. To delete
                the machine itself, use Add machine, Guide me, How to delete it.
              </p>
              <Button
                size="sm"
                variant="destructive"
                disabled={acting}
                onClick={() => void act(remove)}
              >
                Remove {machine.name}
              </Button>
            </div>
          )}
        </div>
      )}
    </SettingRow>
  );
}
