import { PanelRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { TabLine } from '@/components/controls/TabLine';

export type SideTab = 'comments' | 'about';

/** What is beside the diff: every comment, or what the pull request is. */
export function SideColumn(props: {
  tab: SideTab;
  onTab: (tab: SideTab) => void;
  /** How many comments there are. */
  comments: number;
  onHide: () => void;
  children: ReactNode;
}) {
  return (
    <>
      <div className="flex h-10 shrink-0 items-center justify-between border-b px-1.5">
        <TabLine
          label="Comments or details"
          look="pill"
          tabs={[
            [
              'comments',
              <>
                Comments{' '}
                <span className="text-muted-foreground tabular-nums">{props.comments}</span>
              </>,
            ],
            ['about', 'About'],
          ]}
          value={props.tab}
          onChange={props.onTab}
        />
        <IconButton
          label="Hide comments and details"
          icon={PanelRight}
          size="icon-xs"
          onClick={props.onHide}
        />
      </div>
      <div
        role="tabpanel"
        data-testid={`pr-${props.tab}`}
        className="min-h-0 flex-1 overflow-y-auto"
      >
        {props.children}
      </div>
    </>
  );
}
