import { type KeyboardEvent, useRef } from 'react';
import { Button } from '@/components/ui/button';
import { moveAmong } from '@/lib/keyboard/moveAmong';
import { cn } from '@/lib/utils';
import { useSelectedInView } from '@/lib/window/useSelectedInView';
import type { ListedPanel, SidePanelId } from '../panelTypes';
import { PaneTip } from './PaneTip';

/** Seven of them fit the slimmest column. */
const ICON =
  'relative text-muted-foreground hover:text-foreground has-[>svg]:px-1 @2xs:has-[>svg]:px-1.5 @md:has-[>svg]:px-2.5';

/**
 * The column's icons. First its panels, as tabs: the one it shows is the one selected, by its name
 * too where there is room, and the arrows move between them. Then, past a line, what opens as a tab
 * of the file area, which is where it shows as selected.
 */
export function PaneSwitch(props: {
  panels: readonly ListedPanel[];
  /** The panel the column shows. */
  current?: SidePanelId;
  alerts: Partial<Record<SidePanelId, string>>;
  onPick: (panel: SidePanelId) => void;
}) {
  const { panels, current, alerts, onPick } = props;
  const list = useRef<HTMLDivElement>(null);
  // A slim column with many panels scrolls its icons.
  useSelectedInView(list, current);
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const tabs = [...event.currentTarget.querySelectorAll<HTMLElement>('[role=tab]')];
    // The panel shown goes with the focus.
    if (moveAmong(event, tabs, event.target as Element, true))
      (document.activeElement as HTMLElement).click();
  };
  const columns = panels.filter(({ place }) => place === 'column');
  const openers = panels.filter(({ place }) => place === 'area');
  const stop = columns.some(({ id }) => id === current) ? current : columns[0]?.id;
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset is a form's; this groups buttons.
    <div
      role="group"
      aria-label="Side panels"
      className="-m-[3px] flex min-w-0 items-center overflow-x-auto p-[3px] [scrollbar-width:none]"
    >
      <div
        ref={list}
        role="tablist"
        aria-label="Shown in the column"
        className="flex items-center @md:gap-0.5"
        onKeyDown={onKeyDown}
      >
        {columns.map(({ id, label, icon: Icon, picture, shortcut, marked }) => {
          const on = id === current;
          const alert = on ? undefined : alerts[id];
          return (
            <PaneTip
              key={id}
              text={marked ? `${label}, ${marked.says}` : label}
              shortcut={shortcut}
            >
              <Button
                type="button"
                variant="ghost"
                size="sm"
                role="tab"
                aria-selected={on}
                aria-label={[label, alert, marked?.says].filter(Boolean).join(', ')}
                tabIndex={id === stop ? 0 : -1}
                className={cn(
                  ICON,
                  // A tint of the accent color and its ring: visible on a light pane as on a dark one.
                  on &&
                    'bg-primary/10 text-primary ring-1 ring-primary/30 ring-inset hover:bg-primary/15 hover:text-primary',
                )}
                onClick={() => onPick(id)}
              >
                {picture ?? <Icon aria-hidden />}
                {on && <span className="hidden @md:inline">{label}</span>}
                {marked && <WorkMark count={marked.count} />}
                {alert && <AlertDot />}
              </Button>
            </PaneTip>
          );
        })}
      </div>
      {columns.length > 0 && openers.length > 0 && (
        <span aria-hidden className="mx-1 h-4 w-px shrink-0 bg-border" />
      )}
      {openers.map(({ id, label, icon: Icon, shortcut }) => (
        <PaneTip key={id} text={`${label}, opens as a tab`} shortcut={shortcut}>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            aria-label={label}
            className={ICON}
            onClick={() => onPick(id)}
          >
            <Icon aria-hidden />
          </Button>
        </PaneTip>
      ))}
    </div>
  );
}

/** How many files changed, on the corner of Git's icon; a dot when all is committed and only ahead. */
function WorkMark({ count }: { count: number }) {
  return count > 0 ? (
    <span
      aria-hidden
      className="absolute top-0 right-0 grid h-3.5 min-w-3.5 place-items-center rounded-full bg-state-working px-1 font-medium text-[10px] text-background leading-none tabular-nums"
    >
      {count > 99 ? '99+' : count}
    </span>
  ) : (
    <span aria-hidden className="absolute top-1 right-1 size-1.5 rounded-full bg-state-working" />
  );
}

/** The red dot on a button whose panel has something new; the button's label says what. */
export function AlertDot() {
  return (
    <span
      data-testid="pane-alert"
      aria-hidden
      className="absolute top-1 right-1 size-1.5 rounded-full bg-state-failed"
    />
  );
}
