import { PanelLeft, Search } from 'lucide-react';
import type { MouseEvent } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { CountPill } from '@/components/figures/CountPill';
import { Kbd } from '@/components/text/Kbd';
import { Button } from '@/components/ui/button';
import { placeLabel, type SidebarPlace } from './useSidebarPlaces';
import { WaitingDot } from './WaitingDot';

/** The sidebar's fixed top block: Search, Collapse, and a row for each main place. */
export function SidebarTop(props: {
  places: readonly SidebarPlace[];
  searchShortcut: string;
  onSearch: () => void;
  onCollapse: (event: MouseEvent) => void;
}) {
  return (
    <div data-testid="sidebar-top" className="shrink-0 border-b p-2">
      <div className="mb-1.5 flex items-center gap-1">
        <Button
          variant="ghost"
          size="sm"
          data-testid="search-trigger"
          className="min-w-0 flex-1 justify-start bg-foreground/5 px-2 font-normal text-[13px] text-muted-foreground has-[>svg]:px-2"
          onClick={props.onSearch}
        >
          <Search aria-hidden />
          <span className="flex-1 text-left">Search</span>
          <Kbd shortcut={props.searchShortcut} />
        </Button>
        <IconButton label="Collapse sidebar" icon={PanelLeft} onClick={props.onCollapse} />
      </div>
      <nav aria-label="Workspace" className="grid gap-px">
        {props.places.map((place) => (
          <SidebarRow key={place.id} place={place} />
        ))}
      </nav>
    </div>
  );
}

function SidebarRow({ place }: { place: SidebarPlace }) {
  const { icon: Icon, count = 0, waiting = 0 } = place;
  return (
    <Button
      variant="ghost"
      size="sm"
      data-testid={`nav-${place.id}`}
      aria-label={placeLabel(place)}
      aria-current={place.current ? 'page' : undefined}
      className="h-7 w-full justify-start gap-2.5 px-2 font-normal text-[13px] aria-[current=page]:bg-accent has-[>svg]:px-2"
      onClick={place.open}
    >
      <Icon aria-hidden className="text-muted-foreground" />
      {place.label}
      <span className="ml-auto flex items-center gap-1.5">
        {waiting > 0 && <WaitingDot />}
        {count > 0 && <CountPill count={count} className="tabular-nums" />}
      </span>
    </Button>
  );
}
