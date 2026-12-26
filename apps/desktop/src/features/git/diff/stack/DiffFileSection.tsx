import type { DiffRow } from '@mesa/core';
import type { MouseEvent, ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';
import type { DiffFile } from '../diffFiles';
import { type DiffLayout, GitDiffRows, type LineSlots, type Wanted } from '../GitDiffRows';
import { ImageChange } from '../images/ImageChange';
import { type ImageSource, isImage } from '../images/imageSides';
import type { HunkAction } from '../lines/HunkBar';
import type { DiffLook } from '../look/diffLook';
import { DiffFileHeader } from './DiffFileHeader';
import { type ReadWhole, useWholeFile } from './useWholeFile';

/** One file of a diff of many, as the stack hands it on: its caller may add to it. */
export type StackedFile = {
  file: DiffFile;
  look: DiffLook;
  layout: DiffLayout;
  fontSize: number;
  folded: boolean;
  onFold: () => void;
  viewed: boolean;
  onViewed: (viewed: boolean) => void;
  /** The lines of the files before it (GitDiffRows). */
  above: number;
  wanted?: Wanted;
  onOpenFile?: (file: DiffFile, event: MouseEvent) => void;
  readWhole?: ReadWhole;
  /** Where its image is on each side; none: an image shows as Git's own line about it. */
  image?: ImageSource;
  hunks?: HunkAction;
};

/** One changed file under its header: its lines, or its image on both sides. */
export function DiffFileSection(
  props: Omit<StackedFile, 'readWhole'> & {
    rows: DiffRow[];
    onWhole?: () => void;
    /** What shows above its lines, on them, and in its header. */
    before?: ReactNode;
    slots?: LineSlots;
    actions?: ReactNode;
  },
) {
  const { file, look, rows } = props;
  return (
    <section aria-label={file.path} data-diff-file={file.key} className="border-b">
      <DiffFileHeader
        file={file}
        folded={props.folded}
        onFold={props.onFold}
        viewed={props.viewed}
        onViewed={props.onViewed}
        onOpenFile={props.onOpenFile}
      >
        {props.actions}
      </DiffFileHeader>
      {!props.folded && (
        <>
          {props.before && <div className="px-3">{props.before}</div>}
          {props.image && isImage(file.path) ? (
            <ImageChange file={file} source={props.image} />
          ) : rows.length ? (
            <GitDiffRows
              rows={rows}
              path={file.path}
              layout={props.layout}
              fontSize={props.fontSize}
              look={look}
              slots={props.slots}
              hunks={look.ignoreSpace ? undefined : props.hunks}
              above={props.above}
              wanted={props.wanted}
              onWhole={props.onWhole}
            />
          ) : (
            <Muted size="xs" className="px-3 py-2">
              {look.ignoreSpace ? 'Only white space changed.' : 'No lines to show.'}
            </Muted>
          )}
        </>
      )}
    </section>
  );
}

/** A file of a diff with nothing added to it. */
export function PlainFile({ readWhole, ...section }: StackedFile) {
  return <DiffFileSection {...section} {...useWholeFile(section.file, readWhole)} />;
}
