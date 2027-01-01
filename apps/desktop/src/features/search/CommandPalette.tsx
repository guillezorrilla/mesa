import type { Bot, ProjectRow, SavedPrompt, Shortcuts, TreeRow } from '@mesa/core';
import { type CommandId, type SearchHit, searchWorkspace } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { Kbd } from '@/components/text/Kbd';
import { Muted } from '@/components/text/Muted';
import { Command, CommandGroup, CommandInput, CommandList } from '@/components/ui/command';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { type FilesPlace, useFoundFiles } from '@/features/files/quick/useFoundFiles';
import type { FileTarget } from '@/features/files/tabs/tab';
import { PaletteFiles } from './PaletteFiles';
import { PaletteRow } from './PaletteRow';

/** The full command palette, or the Session switcher: the palette listing only sessions. */
export type PaletteMode = 'all' | 'sessions';

const HEADINGS: Record<SearchHit['kind'], string> = {
  navigation: 'Navigation',
  action: 'Actions',
  setting: 'Settings',
  project: 'Projects',
  bot: 'Bots',
  session: 'Recent sessions',
  prompt: 'Saved prompts',
  vault: 'Vault',
  impact: 'Impact',
};

/** At most this many files: Quick Open lists the rest. */
const FILES = 8;
/** The kinds that only follow a match: the files come before them. */
const AFTER_FILES: readonly SearchHit['kind'][] = ['impact', 'vault'];
const GROUP =
  '[&_[cmdk-group-heading]]:text-[11px] [&_[cmdk-group-heading]]:uppercase [&_[cmdk-group-heading]]:tracking-wider';

/** Core returns each kind's hits together: runs of one kind, in core's order. */
const groups = (hits: SearchHit[]) =>
  hits.reduce<[SearchHit, ...SearchHit[]][]>((runs, hit) => {
    const last = runs.at(-1);
    if (last?.[0].kind === hit.kind) last.push(hit);
    else runs.push([hit]);
    return runs;
  }, []);

/**
 * A keyboard-first view of the index `mesa search` prints, in the order core ranks it; in
 * `sessions` mode, the Session switcher. Switch session and Backspace on an empty query move
 * between the two.
 */
export function CommandPalette(props: {
  mode: PaletteMode | undefined;
  onMode: (mode: PaletteMode) => void;
  onClose: () => void;
  onSelect: (hit: SearchHit) => void;
  projects: readonly ProjectRow[];
  bots?: readonly Bot[];
  sessions: readonly TreeRow[];
  prompts?: readonly SavedPrompt[];
  shortcuts: Shortcuts;
  /** A session is in view, for Share session. */
  canShare?: boolean;
  /** Whose files it offers for typed words, when what is in view has any. */
  files?: FilesPlace;
  onFile: (target: FileTarget) => void;
  returnFocus: HTMLElement | null;
}) {
  const switcher = props.mode === 'sessions';
  const [query, setQuery] = useState('');
  // Closed by choosing a hit: focus stays where its action puts it, not back on the trigger.
  const chosen = useRef(false);
  // Each mode opened starts with no words; closing keeps them while the dialog fades.
  const [lastMode, setLastMode] = useState(props.mode);
  if (props.mode !== lastMode) {
    setLastMode(props.mode);
    if (props.mode) setQuery('');
  }
  useEffect(() => {
    if (props.mode) chosen.current = false;
  }, [props.mode]);
  useEffect(() => {
    if (!props.mode && !chosen.current) props.returnFocus?.focus();
  }, [props.mode, props.returnFocus]);
  const typed = props.mode === 'all' && query.trim() !== '';
  const found = useFoundFiles(props.files, typed ? query : undefined);
  const files = found.hits.slice(0, FILES);
  const hits = searchWorkspace(props.projects, props.sessions, query, {
    bots: props.bots,
    prompts: props.prompts,
    shortcuts: props.shortcuts,
    canShare: props.canShare,
    canOpenFile: props.files !== undefined,
    sessionsOnly: switcher,
  });
  /** Closed first, so the focus trap is gone before the action moves focus. */
  const closeFor = (act: () => void) => {
    chosen.current = true;
    flushSync(props.onClose);
    act();
  };
  const choose = (hit: SearchHit) =>
    hit.kind === 'action' && hit.id === ('switch-session' satisfies CommandId)
      ? props.onMode('sessions')
      : closeFor(() => props.onSelect(hit));
  const empty = switcher
    ? !hits.length
    : !files.length && hits.every((hit) => hit.kind === 'vault');
  const runs = groups(hits);
  const after = runs.filter(([hit]) => AFTER_FILES.includes(hit.kind));
  const group = (run: [SearchHit, ...SearchHit[]]) => (
    <CommandGroup
      key={run[0].kind}
      heading={switcher ? 'Sessions' : HEADINGS[run[0].kind]}
      className={GROUP}
    >
      {run.map((hit) => (
        <PaletteRow
          key={`${hit.kind}:${hit.id}`}
          hit={hit}
          session={
            hit.kind === 'session'
              ? props.sessions.find((session) => session.id === hit.id)
              : undefined
          }
          bot={hit.kind === 'bot' ? props.bots?.find(({ name }) => name === hit.id) : undefined}
          switcher={switcher}
          onChoose={() => choose(hit)}
        />
      ))}
    </CommandGroup>
  );
  return (
    <Dialog open={props.mode !== undefined} onOpenChange={(open) => !open && props.onClose()}>
      <DialogContent
        data-testid="command-palette"
        data-mode={props.mode}
        showCloseButton={false}
        aria-describedby={undefined}
        className="top-[15%] flex max-h-[min(72vh,640px)] translate-y-0 flex-col gap-0 overflow-hidden p-0 sm:max-w-2xl"
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          if (!chosen.current) props.returnFocus?.focus();
        }}
      >
        <DialogTitle className="sr-only">{switcher ? 'Switch session' : 'Search Mesa'}</DialogTitle>
        {/* Keyed by mode, so a switch starts with its first row selected. */}
        <Command key={props.mode} shouldFilter={false} className="min-h-0 flex-1 bg-background">
          <div className="flex items-center border-b pr-4 [&_[data-slot=command-input-wrapper]]:h-14 [&_[data-slot=command-input-wrapper]]:flex-1 [&_[data-slot=command-input-wrapper]]:border-0 [&_[data-slot=command-input-wrapper]]:px-4">
            <CommandInput
              // A mode switch remounts the input: it takes the focus back for typing.
              autoFocus
              data-testid="palette-query"
              aria-label={switcher ? 'Switch to a session' : 'Search Mesa'}
              value={query}
              onValueChange={setQuery}
              placeholder={
                switcher
                  ? 'Switch to a session...'
                  : 'Search commands, settings, projects, bots, sessions...'
              }
              className="h-14 text-base"
              onKeyDown={(event) => {
                if (switcher && event.key === 'Backspace' && !query) {
                  event.preventDefault();
                  props.onMode('all');
                }
              }}
            />
            <Kbd>esc</Kbd>
          </div>
          <CommandList className="max-h-none min-h-24 flex-1 p-2" aria-label="Search results">
            {empty && (
              <Muted data-testid="palette-empty" className="p-4 text-center">
                {switcher
                  ? query
                    ? 'No session matches.'
                    : 'No open sessions.'
                  : 'No matches. Try a project, bot, session, or action.'}
              </Muted>
            )}
            {runs.filter((run) => !after.includes(run)).map(group)}
            <PaletteFiles
              files={files}
              className={GROUP}
              onChoose={({ path }) =>
                closeFor(() =>
                  props.onFile({
                    checkout: props.files?.checkout,
                    path,
                    line: found.line,
                    focus: true,
                  }),
                )
              }
            />
            {after.map(group)}
          </CommandList>
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1 border-t px-4 py-2 text-muted-foreground text-xs">
            <span className="flex items-center gap-1">
              <Kbd>↑</Kbd>
              <Kbd>↓</Kbd> navigate
            </span>
            <span className="flex items-center gap-1">
              <Kbd>enter</Kbd> select
            </span>
            <span className="flex items-center gap-1">
              <Kbd>esc</Kbd> close
            </span>
          </div>
        </Command>
      </DialogContent>
    </Dialog>
  );
}
