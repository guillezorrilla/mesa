import type { Shortcuts } from '@mesa/core';
import { DEFAULT_SHORTCUTS, FIXED_SHORTCUTS } from '@mesa/core/browser';
import { Keyboard, X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Muted } from '@/components/text/Muted';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import { CustomShortcut } from './CustomShortcut';
import { ShortcutRow } from './ShortcutRow';
import { CUSTOM, FILE_AREA, PROJECT, SIDE_PANE } from './shortcutNames';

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
            <FixedSection title="Open files" shortcuts={FILE_AREA} />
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
