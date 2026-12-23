import { Button } from '@/components/ui/button';
import { keyCaps } from '@/lib/keyboard/shortcutKeys';
import { cn } from '@/lib/utils';
import type { ListedPanel, SidePanelId } from './sidePanels';

/** The pane's switch: one icon per panel the session can show, the open one with its name. */
export function PaneSwitch(props: {
  panels: readonly ListedPanel[];
  open?: SidePanelId;
  alerts: Partial<Record<SidePanelId, string>>;
  onPick: (panel: SidePanelId) => void;
}) {
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset is a form's; this groups toggles.
    <div role="group" aria-label="Side panels" className="flex min-w-0 items-center gap-0.5">
      {props.panels.map(({ id, label, icon: Icon, picture, shortcut }) => {
        const on = id === props.open;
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
              'relative px-2',
              // A tint of the accent color and its ring: visible on a light pane as on a dark one.
              on
                ? 'bg-primary/10 text-primary ring-1 ring-primary/30 ring-inset hover:bg-primary/15 hover:text-primary'
                : 'text-muted-foreground hover:text-foreground',
            )}
            onClick={() => props.onPick(id)}
          >
            {picture ?? <Icon aria-hidden />}
            {on && label}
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
