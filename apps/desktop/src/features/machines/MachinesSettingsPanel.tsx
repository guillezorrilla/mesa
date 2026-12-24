import { Plus } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';
import { aboutMac, PlaceContext, usePlace } from '@/lib/place/usePlace';
import { askMac } from './askMac';
import { MachineRow } from './MachineRow';

/** Settings > Machines: the list this Mac keeps, whatever the window shows. */
export function MachinesSettingsPanel({ onOpen }: { onOpen: () => void }) {
  const place = usePlace();
  const { mac } = place;
  const machines = place.known?.machines ?? [];
  /** The machines that have a copy of this Mac's work, which can be undone. */
  const [copied, setCopied] = useState<string[]>([]);
  /** One that was taken off the list while Mesa's key could not be taken out there. */
  const [keyLeft, setKeyLeft] = useState<string>();
  useEffect(() => {
    void askMac(mac, 'machines.moves').then(
      (read) =>
        read.ok && setCopied(read.data.flatMap(({ state, to }) => (state === 'undone' ? [] : to))),
    );
  }, [mac]);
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
            onRemoved={(gone) => setKeyLeft(gone.keyLeft && gone.name)}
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
          {keyLeft && (
            <Muted role="status">
              {keyLeft} did not answer, so the line of Mesa's key is still there. It opens nothing
              any more, as this Mac has forgotten the key. To tidy up, delete the line that ends
              with "mesa" in ~/.ssh/authorized_keys on the machine.
            </Muted>
          )}
        </SettingRow>
      </SettingSection>
    </PlaceContext>
  );
}
