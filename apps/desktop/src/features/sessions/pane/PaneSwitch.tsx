import { Button } from '@/components/ui/button';
import { keyCaps } from '@/lib/keyboard/shortcutKeys';
import { cn } from '@/lib/utils';
import type { ListedPanel, SidePanelId } from './panelTypes';

/**
 * The column's icons: one per panel the session can show, pressed while it shows, in the column or
 * as the file area's tab. A wide column has room for the open one's name.
 */
export function PaneSwitch(props: {
  panels: readonly ListedPanel[];
  open: readonly SidePanelId[];
  alerts: Partial<Record<SidePanelId, string>>;
  onPick: (panel: SidePanelId) => void;
}) {
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset is a form's; this groups toggles.
    <div
      role="group"
      aria-label="Side panels"
      className="-m-[3px] flex min-w-0 items-center overflow-x-auto p-[3px] [scrollbar-width:none] @md:gap-0.5"
    >
      {props.panels.map(({ id, label, place, icon: Icon, picture, shortcut }) => {
        const on = props.open.includes(id);
        const alert = on ? undefined : props.alerts[id];
        return (
          <Button
            key={id}
            type="button"
            variant="ghost"
            size="sm"
            aria-label={alert ? `${label}, ${alert}` : label}
            aria-pressed={on}
            title={`${label} (${keyCaps(shortcut).join('')})`}
            className={cn(
              // Nine of them fit the narrowest column beside its menu.
              'relative has-[>svg]:px-1.5 @md:has-[>svg]:px-2.5',
              // A tint of the accent color and its ring: visible on a light pane as on a dark one.
              on
                ? 'bg-primary/10 text-primary ring-1 ring-primary/30 ring-inset hover:bg-primary/15 hover:text-primary'
                : 'text-muted-foreground hover:text-foreground',
            )}
            onClick={() => props.onPick(id)}
          >
            {picture ?? <Icon aria-hidden />}
            {on && place === 'column' && <span className="hidden @md:inline">{label}</span>}
            {alert && <AlertDot />}
          </Button>
        );
      })}
    </div>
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
