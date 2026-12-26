import type { DoctorReport } from '@mesa/core';
import { ChevronDown, ChevronRight, CircleCheck, X } from 'lucide-react';
import { useRef, useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { type Message, warningOf } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import { MachinesSettingsPanel } from '@/features/machines/MachinesSettingsPanel';
import { companyOf, unusable } from '@/features/organization/company';
import { OrganizationPanel } from '@/features/organization/OrganizationPanel';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { LiveActions } from '@/lib/place/LiveActions';
import { usePlace } from '@/lib/place/usePlace';
import { cn } from '@/lib/utils';
import { useTypedGuard } from '@/lib/window/useTypedGuard';
import { AgentSettingsPanel } from './agents/AgentSettingsPanel';
import { CATEGORIES, type SettingsCategory } from './categories';
import { ConnectionSettingsPanel } from './connections/ConnectionSettingsPanel';
import { DecisionSettingsPanel } from './decisions/DecisionSettingsPanel';
import { FilesSettingsPanel } from './files/FilesSettingsPanel';
import { AdvancedSettingsPanel } from './general/AdvancedSettingsPanel';
import { GeneralSettingsPanel } from './general/GeneralSettingsPanel';
import { LibrarySettingsPanel } from './library/LibrarySettingsPanel';
import { NotificationSettingsPanel } from './notifications/NotificationSettingsPanel';
import { PhonePushSection } from './phone/PhonePushSection';
import { PhoneSettingsPanel } from './phone/PhoneSettingsPanel';
import { ProjectSettingsPanel } from './project/ProjectSettingsPanel';
import { SessionSettingsPanel } from './sessions/SessionSettingsPanel';
import { SharingSettingsPanel } from './sharing/SharingSettingsPanel';
import { TerminalSettingsPanel } from './terminal/TerminalSettingsPanel';
import { SettingsQuery } from './useMatches';
import { SettingsContext } from './useSettings';
import { WorktreeSettingsPanel } from './worktrees/WorktreeSettingsPanel';

/** Screens the settings window hands off to; it closes first. */
type SettingsDestination = 'doctor' | 'prompts' | 'shortcuts' | 'backup' | 'usage' | 'company';

/** The Settings window: the profile, a searchable category tree, and each category's rows. */
export function SettingsDialog(props: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  category?: SettingsCategory;
  /** The project Projects opens on. */
  project?: string;
  doctor?: DoctorReport;
  doctorBusy: boolean;
  onRecheck: () => void;
  onNavigate: (to: SettingsDestination) => void;
  onReplayTour: () => void;
  /** After a field is saved, so the app re-reads what it applies (theme, fonts). */
  onChanged: () => void;
}) {
  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <DialogContent
        data-testid="settings"
        showCloseButton={false}
        // Escape first leaves the field it is in: a search empties, typed text goes back.
        onEscapeKeyDown={(event) => {
          const at = event.target;
          if (!(at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement)) return;
          if (
            ['checkbox', 'radio', 'range'].includes(at.type) ||
            (at.type === 'search' && !at.value)
          )
            return;
          event.preventDefault();
          if (at.type !== 'search') at.blur();
        }}
        className="grid h-[85vh] grid-rows-[auto_minmax(0,1fr)] gap-0 overflow-hidden bg-card p-0 sm:max-w-5xl"
      >
        <SettingsBody {...props} />
      </DialogContent>
    </Dialog>
  );
}

function SettingsBody(props: Parameters<typeof SettingsDialog>[0]) {
  const [category, setCategory] = useState<SettingsCategory>(props.category ?? 'general');
  const [query, setQuery] = useState('');
  const config = useCommand('config.get');
  const profile = useCommand('profile.get');
  const { machine } = usePlace();
  const run = useRun();
  const { acting, act } = useAct();
  const [saved, setSaved] = useState(0);
  const pane = useRef<HTMLDivElement>(null);
  // A setup on the page (your own bucket) is dropped by leaving the page.
  const guard = useTypedGuard(() => !!pane.current?.querySelector('[data-setup=started]'));
  const saveAll = (fields: readonly (readonly [string, unknown])[]) =>
    void act(async () => {
      // A save's warning (a setup written as one command string, #1033) stays until dismissed.
      let warned: Message | undefined;
      for (const [path, value] of fields) {
        const saved = await run('config.set', { path, value });
        if (!saved) return undefined;
        warned = warningOf(saved) ?? warned;
      }
      await config.refresh();
      props.onChanged();
      setSaved((n) => n + 1);
      return warned;
    });
  const save = (path: string, value: unknown) => saveAll([[path, value]]);
  const reload = async () => {
    await config.refresh();
    props.onChanged();
  };
  const go = (to: SettingsDestination) => {
    props.onOpenChange(false);
    props.onNavigate(to);
  };
  const show = (next: SettingsCategory, section?: string) => {
    if (next !== category) return guard.leave(() => turn(next, section));
    turn(next, section);
  };
  const turn = (next: SettingsCategory, section?: string) => {
    guard.stay();
    setQuery('');
    setCategory(next);
    // Only the page scrolls: scrollIntoView would move the window's own head away.
    requestAnimationFrame(() => {
      const at = pane.current;
      const to = section ? at?.querySelector(`#settings-${section}`) : undefined;
      at?.scrollTo({
        top: to
          ? to.getBoundingClientRect().top - at.getBoundingClientRect().top + at.scrollTop - 16
          : 0,
      });
    });
  };
  const page = (id: SettingsCategory) =>
    ({
      general: (
        <GeneralSettingsPanel
          doctor={props.doctor}
          doctorBusy={props.doctorBusy}
          onRecheck={props.onRecheck}
          onDoctor={() => go('doctor')}
          onBotsTour={() => props.onOpenChange(false)}
          onReplayTour={() => {
            props.onOpenChange(false);
            props.onReplayTour();
          }}
        />
      ),
      organization: <OrganizationPanel onGuide={() => go('company')} />,
      sessions: <SessionSettingsPanel onSavedPrompts={() => go('prompts')} />,
      terminal: <TerminalSettingsPanel onShortcuts={() => go('shortcuts')} />,
      files: <FilesSettingsPanel />,
      git: <WorktreeSettingsPanel />,
      projects: <ProjectSettingsPanel project={props.project} onChanged={props.onChanged} />,
      notifications: <NotificationSettingsPanel />,
      agents: <AgentSettingsPanel doctor={props.doctor} />,
      connections: <ConnectionSettingsPanel />,
      machines: <MachinesSettingsPanel onOpen={() => props.onOpenChange(false)} />,
      phone: (
        <>
          <PhoneSettingsPanel />
          <PhonePushSection />
        </>
      ),
      sharing: <SharingSettingsPanel />,
      library: <LibrarySettingsPanel />,
      decisions: <DecisionSettingsPanel />,
      advanced: <AdvancedSettingsPanel onBackup={() => go('backup')} onUsage={() => go('usage')} />,
    })[id];
  // The machines are this Mac's; every other setting is the shown place's, off while it is away.
  const settingsOf = (id: SettingsCategory) =>
    id === 'machines' ? (
      page(id)
    ) : (
      // LiveActions has no box, so the space between the sections is given in it.
      <LiveActions>
        <div className="space-y-8">{page(id)}</div>
      </LiveActions>
    );
  const known = companyOf(config.data);
  const company = known && { ...known, show: () => show('organization') };
  const missing = [
    // Without a company there is only the guide for setting one up.
    ...(company ? [] : ['company', 'set']),
    // The company's own store has no section of its own.
    ...(known?.sets('sharing.store') || known?.sets('sharing.bucket') ? ['store'] : []),
  ];
  const categories = CATEGORIES.map((entry) => ({
    ...entry,
    sections: entry.sections.filter(([id]) => !missing.includes(id)),
  }));
  const current = categories.find((entry) => entry.id === category) ?? categories[0];
  return (
    <>
      {guard.ask}
      <div className="flex items-center justify-between border-b px-5 py-3">
        <DialogTitle>Settings</DialogTitle>
        <DialogDescription className="sr-only">
          Profile settings, saved through mesa config set.
        </DialogDescription>
        <span role="status" className="ml-auto mr-3 text-muted-foreground text-xs">
          {saved > 0 && (
            <span
              key={saved}
              className="fade-out fill-mode-forwards flex animate-out items-center gap-1.5 delay-1500 duration-300"
            >
              <CircleCheck aria-hidden className="size-3.5 text-state-idle" /> Saved
            </span>
          )}
        </span>
        <IconButton
          label="Close settings"
          icon={X}
          onClick={() => guard.leave(() => props.onOpenChange(false))}
        />
      </div>
      <div className="grid min-h-0 grid-cols-[18rem_minmax(0,1fr)]">
        <aside className="flex min-h-0 flex-col border-r bg-sidebar">
          <div className="border-b px-5 py-4">
            <p className="truncate text-sm font-semibold">
              Profile: {profile.data?.profile ?? '...'}
              {machine && ` on ${machine}`}
            </p>
            <Muted size="xs" className="truncate" title={profile.data?.dir}>
              {profile.data?.dir}
            </Muted>
          </div>
          <div className="p-3">
            <FilterField
              label="Search settings"
              placeholder="Search settings"
              value={query}
              onChange={(next) =>
                query
                  ? setQuery(next)
                  : guard.leave(() => {
                      guard.stay();
                      setQuery(next);
                    })
              }
              className="py-2"
            />
          </div>
          <nav aria-label="Settings categories" className="min-h-0 flex-1 overflow-y-auto px-3">
            {categories.map((entry) => {
              const open = entry.id === category && !query;
              const Chevron = open ? ChevronDown : ChevronRight;
              return (
                <div key={entry.id}>
                  <button
                    type="button"
                    aria-current={open ? 'page' : undefined}
                    className="flex w-full items-center gap-3 rounded-md px-3 py-2 text-sm text-muted-foreground hover:bg-accent/60 hover:text-foreground aria-[current=page]:bg-picked aria-[current=page]:text-foreground"
                    onClick={() => show(entry.id)}
                  >
                    <entry.icon aria-hidden className="size-4" />
                    <span className="flex-1 text-left">{entry.label}</span>
                    <Chevron aria-hidden className="size-4" />
                  </button>
                  {open && (
                    <div className="my-1 ml-5 border-l pl-3">
                      {entry.sections.map(([id, label]) => (
                        <button
                          key={id}
                          type="button"
                          className="block w-full rounded-md px-2 py-1.5 text-left text-xs text-muted-foreground hover:bg-accent/60 hover:text-foreground"
                          onClick={() => show(entry.id, id)}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
          </nav>
          <Muted size="xs" className="flex items-center gap-2 border-t px-5 py-3">
            <CircleCheck
              aria-hidden
              className={cn('size-4', props.doctor?.healthy && 'text-state-idle')}
            />
            Doctor: {props.doctor ? props.doctor.summary : 'checking...'}
          </Muted>
        </aside>
        <div id="settings-content" ref={pane} className="min-h-0 overflow-y-auto">
          {unusable(config.error) ? (
            <Muted className="p-6">
              No setting can be changed until your IT team fixes Mesa's settings on this Mac.
            </Muted>
          ) : config.data ? (
            <SettingsContext
              value={{ config: config.data, acting, save, saveAll, reload, company }}
            >
              <SettingsQuery value={query}>
                <div className="space-y-8 px-6 py-5 [&:not(:has([data-setting-row]:not([hidden])))_[data-empty]]:block">
                  {query ? (
                    <>
                      <h2 className="text-lg font-medium">Results for "{query}"</h2>
                      <Muted data-empty className="hidden">
                        No settings match.
                      </Muted>
                      {categories.map((entry) => (
                        <div key={entry.id} className="space-y-8">
                          {settingsOf(entry.id)}
                        </div>
                      ))}
                    </>
                  ) : (
                    <>
                      <h2 className="text-lg font-medium">{current?.label}</h2>
                      {current && settingsOf(current.id)}
                    </>
                  )}
                </div>
              </SettingsQuery>
            </SettingsContext>
          ) : (
            <Muted className="p-6">Loading settings...</Muted>
          )}
        </div>
      </div>
    </>
  );
}
