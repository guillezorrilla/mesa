import { useEffect, useEffectEvent, useState } from 'react';
import type { FileAsked } from '@/features/files/search/useFileSearch';
import type { FileTabs } from '@/features/files/tabs/fileTabs';
import { isFile } from '@/features/files/tabs/tab';
import { useFileTabs, useTabsState } from '@/features/files/tabs/useFileTabs';
import type { PreviewPage } from '@/lib/bridge/platform';
import type { BrowserTarget } from '../review/browser/BrowserPanel';
import type { PanelTarget, SidePanelId } from './panelTypes';
import { panelOf, SIDE_PANELS } from './sidePanels';

/** One session's column: the panel it shows, or showed last, and every panel it keeps mounted. */
type PaneState = {
  panel: SidePanelId;
  open: boolean;
  /** The panels opened since the column was: each stays as it was while another shows. */
  kept: readonly SidePanelId[];
};

type Panes = Record<string, PaneState | undefined>;
/** The open files and tools of every session that had any, by session. */
type Areas = Readonly<Record<string, FileTabs>>;
type Targets = Readonly<Record<string, PanelTarget | undefined>>;

/** `pane` showing `panel`. */
const showing = (pane: PaneState | undefined, panel: SidePanelId): PaneState => ({
  panel,
  open: true,
  kept: pane?.kept.includes(panel) ? pane.kept : [...(pane?.kept ?? []), panel],
});

/** Where a session's open files are kept. */
export const areaOf = (session: string, project: string) => ({
  key: `mesa.files.session.${session}`,
  project,
});

/**
 * What the side pane shows for each session: one panel at a time in its column, and a tab of its
 * file area. A session keeps its pane while another is selected, and its panels while the column
 * shows another of them (SidePane keeps them mounted, hidden), so going back finds each as it was;
 * closing the column lets its panels go. A request from a terminal opens its panel once its session
 * is the one selected. `project` is the session's, undefined until it is known.
 */
export function useSidePanel(selectedSession: string | undefined, project?: string) {
  const [panes, setPanes] = useState<Panes>({});
  const [targets, setTargets] = useState<Targets>({});
  const [areas, setAreas] = useState<Areas>({});
  const known = selectedSession !== undefined && project !== undefined;
  const files = useFileTabs(known ? areaOf(selectedSession, project) : { key: '', project: '' });
  const tabs = useTabsState(files);
  if (known && tabs.tabs.length > 0 && areas[selectedSession] !== files)
    setAreas({ ...areas, [selectedSession]: files });
  const [pending, setPending] = useState<{ session: string; target: BrowserTarget }>();
  const aim = (session: string, target: PanelTarget) =>
    setTargets((all) => ({ ...all, [session]: { ...all[session], ...target } }));
  const openPending = useEffectEvent((asked: { session: string; target: BrowserTarget }) => {
    aim(asked.session, { browserTarget: asked.target });
    files.openTool('browser');
    setPending(undefined);
  });
  const arrived = known && pending?.session === selectedSession ? pending : undefined;
  useEffect(() => {
    if (arrived) openPending(arrived);
  }, [arrived]);
  const change = (next: (pane: PaneState | undefined) => PaneState | undefined) => {
    if (selectedSession)
      setPanes((all) => ({ ...all, [selectedSession]: next(all[selectedSession]) }));
  };
  const current = selectedSession ? panes[selectedSession] : undefined;
  const area = tabs.tabs.length > 0 && !tabs.hidden;
  const tab = area ? tabs.tabs.find((each) => each.id === tabs.active) : undefined;
  /** Shows `panel` where it goes: in the column in place of any other, or as a tab. */
  const show = (panel: SidePanelId) => {
    if (panelOf(panel).place === 'column') change((pane) => showing(pane, panel));
    else if (known) files.openTool(panel);
  };
  return {
    /** The selected session's open panel in the column. */
    open: current?.open ? current.panel : undefined,
    /** The selected session's column, once it was opened. */
    current,
    /** Every session's column, the selected one's included. */
    panes,
    areas,
    targets,
    /** The selected session's open files. */
    files,
    /** Its file area shows. */
    area,
    /** What its file area shows: a file, or a tool. */
    file: isFile(tab) ? tab : undefined,
    tool: SIDE_PANELS.find((panel) => panel.id === tab?.id)?.id,
    show,
    /** Shows Search with the keyboard in it, on what is `asked`. */
    search: (asked: FileAsked) => {
      if (!selectedSession) return;
      aim(selectedSession, { searchTarget: asked });
      show('search');
    },
    targetGoals: () => {
      if (selectedSession) aim(selectedSession, { botTarget: { tab: 'goals' } });
    },
    /** Opens item `item` in the bot's panel beside the selected session. */
    showItem: (item: string) => {
      if (selectedSession) aim(selectedSession, { botTarget: { item } });
      show('bot');
    },
    /** Puts the selected session's pane away as it is, to come back to. */
    hide: () => {
      change((pane) => pane && { ...pane, open: false });
      if (area) files.hide();
    },
    /** Closes the selected session's column; only which panel it showed is remembered. */
    close: () => change((pane) => pane && { ...pane, open: false, kept: [] }),
    /** Opens Browser at `url` once `session` is selected. */
    requestBrowser: (session: string, url: string) => setPending({ session, target: { url } }),
    /** Opens Browser on an HTML file once `session` is selected. */
    requestPreview: (session: string, preview: PreviewPage) =>
      setPending({ session, target: { preview } }),
  };
}
