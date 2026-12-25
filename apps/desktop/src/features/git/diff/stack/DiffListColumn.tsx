import type { ReactNode } from 'react';
import { KeptColumn } from '@/components/layout/KeptColumn';

/** The file list's width bounds, default, and arrow-key step, in pixels; `wide` starts wider. */
const LIST_WIDTH = { min: 160, max: 720, initial: 224, step: 32 };
const WIDE_LIST_WIDTH = { ...LIST_WIDTH, initial: 288 };
/** The diff keeps this many pixels beside the list. */
const DIFF_MIN = 240;

/** The column left of a diff, for its file list; `over`: laid over the diff. */
export function DiffListColumn(props: { wide?: boolean; over: boolean; children: ReactNode }) {
  return (
    <KeptColumn
      side="left"
      name="mesa.diff.list.width"
      label="Resize file list"
      bounds={props.wide ? WIDE_LIST_WIDTH : LIST_WIDTH}
      keep={DIFF_MIN}
      over={props.over}
    >
      {props.children}
    </KeptColumn>
  );
}
