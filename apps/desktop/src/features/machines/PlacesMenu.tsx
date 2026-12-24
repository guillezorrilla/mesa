import { Laptop, Plus, Server } from 'lucide-react';
import { MenuChoice, MenuRow } from '@/components/controls/MenuRow';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { usePlace } from '@/lib/place/usePlace';
import { MachineState } from './MachineState';

/** The profile menu's choice of what the window shows: this Mac, or a machine. */
export function PlacesMenu({ onChosen }: { onChosen: () => void }) {
  const place = usePlace();
  if (!place.mac) return null;
  // One that is still being made at Google has nothing to show yet.
  const machines = place.known?.machines.filter((machine) => !machine.google?.at) ?? [];
  return (
    <section aria-label="This window shows" className="space-y-1 border-t pt-2">
      <SectionLabel className="px-2">This window shows</SectionLabel>
      {[undefined, ...machines.map((machine) => machine.name)].map((name) => {
        const on = place.machine === name;
        return (
          <MenuChoice
            key={name ?? ''}
            data-testid="place-choice"
            current={on}
            icon={name ? Server : Laptop}
            onClick={() => {
              onChosen();
              place.show(name);
            }}
          >
            <span className="truncate">{name ?? 'This Mac'}</span>
            {on && place.status && (
              <span className="ml-auto pl-2">
                <MachineState status={place.status} />
              </span>
            )}
          </MenuChoice>
        );
      })}
      <MenuRow
        data-testid="add-machine"
        onClick={() => {
          onChosen();
          place.add();
        }}
      >
        <Plus aria-hidden /> Add machine
      </MenuRow>
    </section>
  );
}
