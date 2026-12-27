import type { TreeRow } from '@mesa/core';
import { PanelLeft, PanelRight, X } from 'lucide-react';
import { Activity, type ReactNode, use, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { FileArea } from '@/features/files/area/FileArea';
import type { FileTabs } from '@/features/files/tabs/fileTabs';
import { useTabsState } from '@/features/files/tabs/useFileTabs';
import { SessionFilesContext } from './files/sessionFiles';
import { PaneTip } from './header/PaneTip';
import type { PanelContext } from './panelTypes';
import { branchOf, projectOf, SIDE_PANELS } from './sidePanels';
import { useClosedPanels } from './useClosedPanels';
import type { SidePaneView } from './useSidePane';

/** One session's file area: its open files, and its changes and its browser as tabs beside them. */
export function SessionArea(props: {
  row: TreeRow;
  tabs: FileTabs;
  view: SidePaneView;
  /** Its session is the one selected, and the area is not put away. */
  shown: boolean;
  context: PanelContext;
  /** The way back to the session, where the pane covers it. */
  start?: ReactNode;
}) {
  const { row, view, context } = props;
  const { tabs } = useTabsState(props.tabs);
  const [menuOpen, setMenuOpen] = useState(false);
  const files = use(SessionFilesContext);
  const open = SIDE_PANELS.filter((panel) => tabs.some((tab) => tab.id === panel.id));
  useClosedPanels(open.map((panel) => ({ session: row.id, panel })));
  const tools = Object.fromEntries(
    open.map((panel) => [
      panel.id,
      {
        label: panel.label,
        icon: <panel.icon aria-hidden className="size-4" />,
        body: panel.render({ ...context, covered: context.covered || menuOpen }),
      },
    ]),
  );
  return (
    <Activity mode={props.shown ? 'visible' : 'hidden'}>
      <FileArea
        tabs={props.tabs}
        project={projectOf(row) ?? ''}
        branch={branchOf(row)}
        tools={tools}
        onOpenFile={view.quickOpen.show}
        onMenu={setMenuOpen}
        onWebLink={files?.web}
        onPreview={files && ((path) => files.preview(row.id, path))}
        onEmptied={view.closeArea}
        start={props.start}
        end={
          <>
            {view.toColumn && (
              <PaneTip text="Show the side panels" end>
                <IconButton
                  label="Show the side panels"
                  icon={view.layout.left ? PanelLeft : PanelRight}
                  title={undefined}
                  onClick={view.toColumn}
                />
              </PaneTip>
            )}
            <PaneTip text="Close the file area, its tabs stay" end>
              <IconButton
                label="Close file area"
                icon={X}
                title={undefined}
                onClick={view.closeArea}
              />
            </PaneTip>
          </>
        }
      />
    </Activity>
  );
}
