import { MoreHorizontal, PanelLeft, Search, SlidersHorizontal } from 'lucide-react';
import type { MouseEvent, ReactNode } from 'react';
import { CountPill } from '@/components/figures/CountPill';
import { TooltipProvider } from '@/components/ui/tooltip';
import { SidebarMoreMenu } from '../SidebarMoreMenu';
import { placeLabel, type SidebarPlace } from '../useSidebarPlaces';
import { WaitingDot } from '../WaitingDot';
import { RailButton } from './RailButton';
import { RailCapped, type RailItem } from './RailCapped';

const STACK = 'flex flex-col items-center gap-0.5';

/**
 * The collapsed sidebar, 48px: its places, the bots and the most pressing projects as icons with
 * tooltips, then More and Settings. A window too short for it scrolls the bots and projects, with
 * no scrollbar.
 */
export function SidebarRail(props: {
  main: readonly SidebarPlace[];
  more: readonly SidebarPlace[];
  bots: readonly RailItem[];
  projects: readonly RailItem[];
  onExpand: (event: MouseEvent) => void;
  onSearch: () => void;
  onSettings: () => void;
}) {
  return (
    <TooltipProvider>
      <div className={STACK}>
        <RailButton label="Expand sidebar" onClick={props.onExpand}>
          <PanelLeft aria-hidden />
        </RailButton>
        <RailButton label="Search" data-testid="search-trigger" onClick={props.onSearch}>
          <Search aria-hidden />
        </RailButton>
      </div>
      <nav aria-label="Workspace" className={`mt-0.5 ${STACK}`}>
        {props.main.map((place) => (
          <RailPlace key={place.id} place={place} />
        ))}
      </nav>
      <div
        data-testid="rail-scroll"
        className="min-h-0 w-full flex-1 overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        <RailGroup label="Bots">
          {props.bots.length > 0 && <RailCapped kind="bots" items={props.bots} />}
        </RailGroup>
        <RailGroup label="Projects">
          {props.projects.length > 0 && <RailCapped kind="projects" items={props.projects} />}
        </RailGroup>
      </div>
      <div className={STACK}>
        <SidebarMoreMenu places={props.more} side="right">
          <RailButton label="More">
            <MoreHorizontal aria-hidden />
          </RailButton>
        </SidebarMoreMenu>
        <RailButton label="Settings" data-testid="sidebar-settings" onClick={props.onSettings}>
          <SlidersHorizontal aria-hidden />
        </RailButton>
      </div>
    </TooltipProvider>
  );
}

function RailPlace({ place }: { place: SidebarPlace }) {
  const { icon: Icon, count = 0, waiting = 0 } = place;
  return (
    <RailButton
      data-testid={`nav-${place.id}`}
      label={placeLabel(place)}
      current={place.current}
      onClick={place.open}
    >
      <Icon aria-hidden />
      {waiting > 0 && <WaitingDot className="absolute top-0.5 right-0.5" />}
      {count > 0 && (
        <CountPill
          count={count}
          className="absolute -top-0.5 -right-0.5 px-1 text-[11px] leading-4 tabular-nums"
        />
      )}
    </RailButton>
  );
}

/** One kind of thing under a short rule; nothing without any. */
function RailGroup(props: { label: string; children: ReactNode }) {
  if (!props.children) return null;
  return (
    <section aria-label={props.label} className={STACK}>
      <div aria-hidden className="my-1.5 h-px w-5 shrink-0 bg-border" />
      {props.children}
    </section>
  );
}
