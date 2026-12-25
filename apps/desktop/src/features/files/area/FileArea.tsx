import { Activity, type ReactNode, useRef, useState } from 'react';
import type { FileTabs } from '../tabs/fileTabs';
import { HeaderSlotContext } from '../viewer/HeaderControls';
import { AreaDialogs } from './AreaDialogs';
import { ConflictBanner } from './ConflictBanner';
import { FileBody } from './FileBody';
import { FileHeader } from './FileHeader';
import { FileTabStrip, type ToolFace } from './FileTabStrip';
import { useFileArea } from './useFileArea';

/**
 * The open files of one place as tabs, and the one shown under its header (CONTEXT.md, File area).
 * `tools` are tabs that hold something else, each kept as it was while another shows.
 */
export function FileArea(props: {
  tabs: FileTabs;
  project: string;
  /** The branch its files are on, when that is not the project's own folder. */
  branch?: string;
  tools?: Readonly<Record<string, ToolFace & { body: ReactNode }>>;
  /** Shows where to pick a file from. */
  onOpenFile?: () => void;
  /** With no tab open. */
  empty?: ReactNode;
  /** Around the tabs. */
  start?: ReactNode;
  end?: ReactNode;
  /** Its keys work wherever the keyboard is. */
  wholeScreen?: boolean;
  onMenu?: (open: boolean) => void;
  /** The last tab was closed. */
  onEmptied?: () => void;
  /** Opens a web address beside the files; none leaves it to the system's browser. */
  onWebLink?: (url: string) => void;
  /** Shows an HTML file as its page; not offered without a browser beside the files. */
  onPreview?: (path: string) => void;
}) {
  const { tabs, project, tools, onPreview } = props;
  const area = useRef<HTMLElement>(null);
  const [controls, setControls] = useState<HTMLElement | null>(null);
  const does = useFileArea({
    tabs,
    project,
    area,
    wholeScreen: props.wholeScreen,
    onEmptied: props.onEmptied,
  });
  const { state, shown, file, settings, asked, answered, close, menuOf } = does;
  return (
    <section
      ref={area}
      aria-label="File area"
      // A tool's own body takes the keyboard instead.
      data-panel-body={file ? '' : undefined}
      tabIndex={-1}
      className="flex min-h-0 min-w-0 flex-1 flex-col bg-background outline-none"
    >
      <FileTabStrip
        tabs={state.tabs}
        active={state.active}
        tools={tools}
        menuOf={menuOf}
        onShow={tabs.show}
        onClose={(id) => void close([id])}
        onOpenFile={props.onOpenFile}
        start={props.start}
        end={props.end}
        onMenu={props.onMenu}
      />
      {file && (
        <HeaderSlotContext value={controls}>
          <FileHeader
            tab={file}
            branch={props.branch}
            project={project}
            line={does.line}
            autosave={settings.autosave}
            onCopyPath={() => void does.copyPath(file.path)}
            onView={(view) => tabs.setView(file.id, view)}
            onSave={() => void tabs.save(file.id)}
            controls={setControls}
            outline={does.outline}
            onOutline={does.toggleOutline}
            onCopyAll={() => does.copyAll(file)}
            onEdit={() => does.editHere(file)}
            onPreview={onPreview && (() => onPreview(file.path))}
          />
          <ConflictBanner
            tab={file}
            onCompare={() => tabs.setView(file.id, file.view === 'compare' ? 'edit' : 'compare')}
            onReload={() => void tabs.reload(file.id)}
            onKeep={() => void tabs.keepMine(file.id)}
            onClose={() => void close([file.id])}
          />
          <FileBody
            tabs={tabs}
            tab={file}
            project={project}
            settings={settings}
            text={does.text}
            outline={does.outline}
            onCopy={(copied, what) => void does.copy(copied, what)}
            onWebLink={props.onWebLink}
            onLine={does.setLine}
          />
        </HeaderSlotContext>
      )}
      {Object.entries(tools ?? {}).map(
        ([id, { body }]) =>
          state.tabs.some((tab) => tab.id === id) && (
            <Activity key={id} mode={id === state.active ? 'visible' : 'hidden'}>
              {body}
            </Activity>
          ),
      )}
      {!shown && props.empty}
      {asked && <AreaDialogs tabs={tabs} asked={asked} onDone={answered} />}
    </section>
  );
}
