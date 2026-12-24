import type { ProviderId, TicketDefaults } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { PromptField } from '@/features/prompts/PromptField';
import { TrackerIcon } from './tracker/TrackerIcon';
import { TRACKERS } from './tracker/trackers';
import { useTicketSettings } from './useTicketSettings';

/**
 * Tasks' settings for one project's ticket sessions: the prompt (its own, or the default all
 * projects share), where a session starts and what it does first, Write notes, Assign to me and
 * Move to In progress; then where the project tracks work, with Change, and anything more its
 * tracker shows there.
 */
export function TicketSettingsPanel(props: {
  project: string;
  projectPrompt: string | null;
  /** The prompt in force: the project's own, else the profile's. */
  prompt: string | null;
  defaults: TicketDefaults;
  /** Null until the project has one. */
  tracker: ProviderId | null;
  /** How many of its tracker's views (or repos) the project follows. */
  following: number;
  onChanged: () => void;
  onSwitch: () => void;
}) {
  const tracker = props.tracker && TRACKERS[props.tracker];
  const {
    saving: acting,
    setDefault,
    setPrompt,
    setSharedPrompt,
  } = useTicketSettings(props.project, props.onChanged);
  const profilePrompt = props.projectPrompt ? undefined : props.prompt;
  return (
    <div className="grid gap-4" data-testid="ticket-settings">
      <Label htmlFor="ticket-prompt" className="grid gap-1.5 font-normal">
        <span className="text-xs text-muted-foreground">Prompt for this project</span>
        <PromptField
          id="ticket-prompt"
          value={props.projectPrompt}
          empty={`Use the default${profilePrompt ? ` (${profilePrompt})` : ''}`}
          disabled={acting}
          onChange={setPrompt}
        />
      </Label>
      {profilePrompt !== undefined && (
        <Label htmlFor="ticket-default-prompt" className="grid gap-1.5 font-normal">
          <span className="text-xs text-muted-foreground">Default for all projects</span>
          <PromptField
            id="ticket-default-prompt"
            value={profilePrompt}
            empty="No prompt"
            disabled={acting}
            onChange={setSharedPrompt}
          />
        </Label>
      )}
      <Label htmlFor="ticket-start" className="grid gap-1.5 font-normal">
        <span className="text-xs text-muted-foreground">Start sessions in</span>
        <NativeSelect
          id="ticket-start"
          value={props.defaults.start}
          disabled={acting}
          onChange={(event) =>
            setDefault({ start: event.currentTarget.value as TicketDefaults['start'] })
          }
        >
          <NativeSelectOption value="worktree">A new worktree per ticket</NativeSelectOption>
          <NativeSelectOption value="checkout">The main checkout</NativeSelectOption>
        </NativeSelect>
      </Label>
      <Label htmlFor="ticket-kind" className="grid gap-1.5 font-normal">
        <span className="text-xs text-muted-foreground">Start sessions to</span>
        <NativeSelect
          id="ticket-kind"
          value={props.defaults.kind}
          disabled={acting}
          onChange={(event) =>
            setDefault({ kind: event.currentTarget.value as TicketDefaults['kind'] })
          }
        >
          <NativeSelectOption value="session">
            Read the ticket, then wait for you
          </NativeSelectOption>
          <NativeSelectOption value="investigate">
            Investigate it and report, code unchanged
          </NativeSelectOption>
          <NativeSelectOption value="goal">
            Finish it as a goal, then push a branch
          </NativeSelectOption>
        </NativeSelect>
      </Label>
      {(
        [
          ['notes', 'Write notes first', 'A summary note in the vault before the session starts'],
          ['assign', 'Assign to me on start', "When the ticket is someone else's or no one's"],
          ['progress', 'Move to In progress on start', 'When it is still to do in its tracker'],
        ] as const
      ).map(([key, label, hint]) => (
        <div key={key} className="flex items-center justify-between gap-4">
          <Label htmlFor={`ticket-${key}`} className="grid gap-0.5 font-normal">
            {label}
            <span className="text-xs text-muted-foreground">{hint}</span>
          </Label>
          <Switch
            id={`ticket-${key}`}
            checked={props.defaults[key]}
            disabled={acting}
            onCheckedChange={(on) => setDefault({ [key]: on })}
          />
        </div>
      ))}
      <div className="flex items-center gap-2.5 border-t pt-3.5">
        {props.tracker && <TrackerIcon tracker={props.tracker} />}
        <span className="grid flex-1 text-sm">
          {tracker ? `Tracks work in ${tracker.name}` : 'No tracker yet'}
          <span className="text-xs text-muted-foreground">
            {tracker
              ? counted(props.following, `followed ${tracker.unit}`)
              : 'Its automations and bots read the views of one tracker'}
          </span>
        </span>
        <Button variant="outline" size="sm" onClick={props.onSwitch}>
          {tracker ? 'Change' : 'Choose'}
        </Button>
      </div>
      {tracker?.Settings && <tracker.Settings />}
    </div>
  );
}
