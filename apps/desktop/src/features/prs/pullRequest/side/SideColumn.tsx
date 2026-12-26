import type { PrRow } from '@mesa/core';
import { PanelRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { TabLine } from '@/components/controls/TabLine';
import { ChecksIcon, checksWords } from '../../checks/ChecksFact';

export type SideTab = 'comments' | 'checks' | 'about';

/** What is beside the diff: every comment, the checks, or what the pull request is. */
export function SideColumn(props: {
  tab: SideTab;
  onTab: (tab: SideTab) => void;
  /** How many comments there are. */
  comments: number;
  /** How its checks stand. */
  checks: NonNullable<PrRow['checks']>;
  onHide: () => void;
  children: ReactNode;
}) {
  return (
    <>
      <div className="flex h-10 shrink-0 items-center justify-between border-b px-1.5">
        <TabLine
          label="Comments, checks or details"
          look="pill"
          tabs={[
            [
              'comments',
              <>
                Comments{' '}
                <span className="text-muted-foreground tabular-nums">{props.comments}</span>
              </>,
            ],
            [
              'checks',
              <span key="checks" className="flex items-center gap-1.5">
                <ChecksIcon state={props.checks.state} label={checksWords(props.checks, true)} />
                Checks
              </span>,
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
