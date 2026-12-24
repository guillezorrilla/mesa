import { Fragment, type KeyboardEvent, type MouseEvent, type ReactNode } from 'react';
import { useTextSizes } from '@/lib/calls/useTextSizes';
import type { DiffFile } from '../diffFiles';
import type { DiffLayout } from '../GitDiffRows';
import type { ImageSource } from '../images/imageSides';
import type { HunkAction } from '../lines/HunkBar';
import type { DiffLook } from '../look/diffLook';
import { PlainFile, type StackedFile } from './DiffFileSection';
import type { DiffStackState } from './useDiffStack';
import { usePlaceSpy } from './usePlaceSpy';
import type { ReadWhole } from './useWholeFile';

/** Opens a file itself, from a click or a key. */
export type OpenFile = (file: DiffFile, event: MouseEvent | KeyboardEvent) => void;

const plain = (section: StackedFile) => <PlainFile {...section} />;

/** The diffs of a patch's files as one that scrolls, each file under its own header. */
export function DiffStack(props: {
  stack: DiffStackState;
  look: DiffLook;
  /** The layout while none is picked. */
  layout: DiffLayout;
  onOpenFile?: OpenFile;
  readWhole?: ReadWhole;
  imageOf?: (file: DiffFile) => ImageSource;
  hunksOf?: (file: DiffFile) => HunkAction | undefined;
  /** Draws a file, for a caller that adds to it. */
  renderFile?: (section: StackedFile) => ReactNode;
  /** What follows the last file. */
  children?: ReactNode;
}) {
  const { stack, look, renderFile = plain, imageOf, hunksOf } = props;
  const { files, folded, isViewed, wanted, scroller } = stack;
  const { diff: fontSize } = useTextSizes();
  usePlaceSpy(stack);
  const layout = stack.twoColumns ? (look.layout ?? props.layout) : 'inline';
  // How many lines come before each file, so the first screens are drawn at once.
  const above: number[] = [];
  let lines = 0;
  for (const file of files) {
    above.push(lines);
    if (!folded(file)) lines += file.rows.length;
  }
  return (
    <div
      ref={scroller}
      data-scroller
      className="min-h-0 min-w-0 flex-1 overflow-y-auto overscroll-contain"
    >
      {files.map((file, i) => (
        <Fragment key={file.key}>
          {renderFile({
            file,
            look,
            layout,
            fontSize,
            folded: folded(file),
            onFold: () => stack.toggleFold(file),
            viewed: isViewed(file),
            onViewed: (viewed) => stack.setViewed(file, viewed),
            above: above[i] ?? 0,
            wanted: wanted?.key === file.key ? wanted.lines : undefined,
            onOpenFile: props.onOpenFile,
            readWhole: props.readWhole,
            image: imageOf?.(file),
            hunks: hunksOf?.(file),
          })}
        </Fragment>
      ))}
      {props.children}
    </div>
  );
}
