import type { MachineRemoved } from '@mesa/core';
import { Plus } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';
import { aboutMac, PlaceContext, usePlace } from '@/lib/place/usePlace';
import { useEvery } from '@/lib/time/useEvery';
import { askMac } from './askMac';
import { CLOUDS } from './cloud/clouds';
import { NOW_MS } from './cloud/useCloud';
import { MachineRow } from './MachineRow';
import { OutLink } from './OutLink';

/** Settings > Machines: the list this Mac keeps, whatever the window shows. */
export function MachinesSettingsPanel({ onOpen }: { onOpen: () => void }) {
  const place = usePlace();
  const { mac } = place;
  const machines = place.known?.machines ?? [];
  /** The machines that have a copy of this Mac's work, which can be undone. */
  const [copied, setCopied] = useState<string[]>([]);
  /** The one that was taken off the list last, and what is left of it. */
  const [gone, setGone] = useState<MachineRemoved>();
  /** What Mesa said of the one that was deleted last. */
  const [deleted, setDeleted] = useState<string>();
  useEffect(() => {
    void askMac(mac, 'machines.moves').then(
      (read) =>
        read.ok && setCopied(read.data.flatMap(({ state, to }) => (state === 'undone' ? [] : to))),
    );
  }, [mac]);
  // One is being made or deleted, maybe with its window closed; between two parts nothing is said of it.
  const works = machines.some(({ cloud }) => cloud?.now || cloud?.at);
  useEvery(place.refreshKnown, works ? NOW_MS : undefined);
  return (
    <PlaceContext value={aboutMac(place)}>
      <SettingSection
        id="machines"
        title="Your machines"
        description="Mesa on another computer, reached over SSH. This list is kept on this Mac."
      >
        {machines.map((machine) => (
          <MachineRow
            key={machine.name}
            machine={machine}
            place={place}
            copied={copied.includes(machine.name)}
            onOpen={onOpen}
            onRemoved={setGone}
            onDeleted={setDeleted}
          />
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
        >
          {deleted && <Muted role="status">{deleted}</Muted>}
          {gone?.cloud && gone.link && (
            <div role="status" className="space-y-2">
              <Muted>
                {gone.name} goes on costing money until you delete it at{' '}
                {CLOUDS[gone.cloud.id].short}.
              </Muted>
              <OutLink link={gone.link} />
            </div>
          )}
          {gone?.keyLeft && (
            <Muted role="status">
              The line of Mesa's key could not be taken out on {gone.name}. It opens nothing any
              more, as this Mac has forgotten the key. To tidy up, delete the line that ends with
              "mesa" in ~/.ssh/authorized_keys on the machine.
            </Muted>
          )}
        </SettingRow>
      </SettingSection>
    </PlaceContext>
  );
}
