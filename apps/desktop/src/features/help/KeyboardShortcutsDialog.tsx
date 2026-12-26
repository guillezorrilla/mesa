import type { Shortcuts } from '@mesa/core';
import { DEFAULT_SHORTCUTS, FIXED_SHORTCUTS } from '@mesa/core/browser';
import { useState } from 'react';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Muted } from '@/components/text/Muted';
import {
  DIALOG_WIDTH,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from '@/components/ui/dialog';
import { cn } from '@/lib/utils';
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
        onEscapeKeyDown={(event) => {
          if (!recording) return;
          event.preventDefault();
          setRecording(undefined);
        }}
        className={cn('gap-0 overflow-hidden bg-card p-0', DIALOG_WIDTH.large)}
      >
        <div className="flex min-h-15 items-center border-b py-3 pr-14 pl-6">
          <DialogTitle>Keyboard shortcuts</DialogTitle>
          <DialogDescription className="sr-only">Mesa's keyboard shortcuts.</DialogDescription>
        </div>
        <div className="grid max-h-[70vh] gap-8 overflow-y-auto px-6 py-5 sm:grid-cols-2">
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
