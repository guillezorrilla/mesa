import type { Shortcuts } from '@mesa/core';
import { DEFAULT_SHORTCUTS, FIXED_SHORTCUTS, shortcutFromKeys } from '@mesa/core/browser';
import { Keyboard, Pencil, X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { warningOf } from '@/components/status/Toast';
import { Kbd } from '@/components/text/Kbd';
import { Muted } from '@/components/text/Muted';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { SIDE_PANELS } from '../sessions/pane/sidePanels';

/** The profile's shortcuts, each customizable, global ones in this order: one label per key. */
const LABELS: Record<keyof Shortcuts, string> = {
  search: 'Command palette',
  switchSession: 'Switch session',
  newSession: 'New session',
  board: 'Go to Sessions',
  toggleUnread: 'Mark session unread or read',
};
const CUSTOM = Object.entries(LABELS).map(([key, label]) => ({
  key: key as keyof Shortcuts,
  label,
}));
const PROJECT = [
  ['Go to file', FIXED_SHORTCUTS.goToFile],
  ['Filter the file tree', FIXED_SHORTCUTS.filterFiles],
  ['Find in files', FIXED_SHORTCUTS.findInFiles],
  ['Start session from the goal box', FIXED_SHORTCUTS.startSession],
] as const;
const SIDE_PANE: (readonly [string, string])[] = [
  ...SIDE_PANELS.map(({ label, shortcut }) => [`Open ${label}`, shortcut] as const),
  ['Move between the session and the pane', FIXED_SHORTCUTS.focusPane],
  ['Full width, and back', FIXED_SHORTCUTS.fullPane],
];
/** Every fixed shortcut by its name, so a customized one cannot take it. */
const FIXED: (readonly [string, string])[] = [
  ['Keyboard shortcuts', FIXED_SHORTCUTS.keyboardShortcuts],
  ['Send feedback', FIXED_SHORTCUTS.sendFeedback],
  ['Switch session between Terminal and Chat', FIXED_SHORTCUTS.toggleChat],
  ...PROJECT,
  ...SIDE_PANE,
];

/** Every Mesa shortcut as key caps; hover a customizable one and press its pencil to record keys. */
export function KeyboardShortcutsDialog(props: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  shortcuts?: Shortcuts;
  onChanged: () => void;
}) {
  const shortcuts = props.shortcuts ?? DEFAULT_SHORTCUTS;
  // Which shortcut is recording: while one is, Escape cancels it instead of closing the dialog.
  const [recording, setRecording] = useState<keyof Shortcuts>();
  return (
    <Dialog
      open={props.open}
      onOpenChange={(open) => {
        setRecording(undefined);
        props.onOpenChange(open);
      }}
    >
      <DialogContent
        data-testid="shortcut-settings"
        showCloseButton={false}
        onEscapeKeyDown={(event) => {
          if (!recording) return;
          event.preventDefault();
          setRecording(undefined);
        }}
        className="gap-0 overflow-hidden bg-card p-0 sm:max-w-3xl"
      >
        <div className="flex items-center justify-between border-b p-4">
          <DialogTitle className="flex items-center gap-3 font-semibold">
            <Keyboard aria-hidden className="size-5 text-state-waiting" /> Keyboard Shortcuts
          </DialogTitle>
          <DialogDescription className="sr-only">Mesa's keyboard shortcuts.</DialogDescription>
          <IconButton label="Close" icon={X} onClick={() => props.onOpenChange(false)} />
        </div>
        <div className="grid max-h-[70vh] gap-8 overflow-y-auto p-5 sm:grid-cols-2">
          <section aria-label="Global">
            <SectionLabel className="mb-3">Global</SectionLabel>
            {CUSTOM.map(({ key, label }) => (
              <CustomShortcut
                key={key}
                name={key}
                label={label}
                shortcuts={shortcuts}
                recording={recording === key}
                onRecording={(on) => setRecording(on ? key : undefined)}
                onChanged={props.onChanged}
              />
            ))}
            <ShortcutRow label="Keyboard shortcuts" shortcut={FIXED_SHORTCUTS.keyboardShortcuts} />
            <ShortcutRow
              label="Send feedback, in its dialog"
              shortcut={FIXED_SHORTCUTS.sendFeedback}
            />
            <ShortcutRow
              label="Switch session between Terminal and Chat"
              shortcut={FIXED_SHORTCUTS.toggleChat}
            />
          </section>
          <div className="grid content-start gap-8">
            <FixedSection title="Side pane" shortcuts={SIDE_PANE} />
            <FixedSection title="Project view" shortcuts={PROJECT} />
          </div>
        </div>
        <Muted size="xs" className="border-t px-4 py-3 text-center">
          Hover over a shortcut and click the pencil to customize it
        </Muted>
      </DialogContent>
    </Dialog>
  );
}

function FixedSection(props: { title: string; shortcuts: readonly (readonly [string, string])[] }) {
  return (
    <section aria-label={props.title}>
      <SectionLabel className="mb-3">{props.title}</SectionLabel>
      {props.shortcuts.map(([label, shortcut]) => (
        <ShortcutRow key={label} label={label} shortcut={shortcut} />
      ))}
    </section>
  );
}

function ShortcutRow(props: { label: string; shortcut: string; children?: React.ReactNode }) {
  return (
    <div className="group flex items-center gap-3 py-2 text-sm">
      <span className="flex-1 text-muted-foreground">{props.label}</span>
      {props.children}
      {/* Unbound: its default key was another action's first (unbindTakenDefaults). */}
      {props.shortcut ? <Kbd shortcut={props.shortcut} /> : <Muted size="xs">Not set</Muted>}
    </div>
  );
}

/** A profile shortcut: its pencil records the next combination, refused if invalid or taken. */
function CustomShortcut(props: {
  name: keyof Shortcuts;
  label: string;
  shortcuts: Shortcuts;
  recording: boolean;
  onRecording: (on: boolean) => void;
  onChanged: () => void;
}) {
  const [error, setError] = useState('');
  const run = useRun();
  const { acting, act } = useAct();
  const record = (event: React.KeyboardEvent) => {
    // Escape is the dialog's (onEscapeKeyDown), which cancels the recording.
    if (event.key === 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    if (['Meta', 'Control', 'Shift', 'Alt'].includes(event.key)) return;
    const value = shortcutFromKeys(event);
    if (!value) return setError('Use Mod plus a letter or digit; common window keys are reserved.');
    const taken =
      CUSTOM.find(({ key }) => key !== props.name && props.shortcuts[key] === value)?.label ??
      FIXED.find(([, shortcut]) => shortcut === value)?.[0];
    if (taken) return setError(`Already used by ${taken}.`);
    props.onRecording(false);
    setError('');
    if (value === props.shortcuts[props.name]) return;
    void act(async () => {
      const result = await run('config.set', { path: `shortcuts.${props.name}`, value });
      if (!result) return undefined;
      props.onChanged();
      return warningOf(result);
    });
  };
  return (
    <div>
      <ShortcutRow label={props.label} shortcut={props.shortcuts[props.name]}>
        {props.recording ? (
          <button
            type="button"
            data-testid={`shortcut-${props.name}`}
            // biome-ignore lint/a11y/noAutofocus: recording starts where the pencil was pressed.
            autoFocus
            className="rounded border border-state-working px-2 py-0.5 text-xs text-state-working"
            onKeyDown={record}
            onBlur={() => props.onRecording(false)}
          >
            Press keys...
          </button>
        ) : (
          <IconButton
            label={`Customize ${props.label}`}
            icon={Pencil}
            size="icon-xs"
            disabled={acting}
            className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
            onClick={() => {
              setError('');
              props.onRecording(true);
            }}
          />
        )}
      </ShortcutRow>
      {error && (
        <p role="alert" className="pb-2 text-xs text-destructive">
          {error}
        </p>
      )}
    </div>
  );
}
