import type { RefObject } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { MarkdownView } from '@/components/text/MarkdownView';
import { ColouredCode } from '@/components/text/markdown/ColouredCode';
import type { MarkdownParts } from '@/components/text/markdown/markdownParts';
import { READING } from '@/components/text/prose';
import type { Place } from '../../tabs/places';
import { useScrollPlace } from '../scrollPlace';
import { NotebookOutput } from './NotebookOutput';
import { type Cell, type Notebook, readNotebook } from './readNotebook';

const read = (text: string): Notebook | { error: string } => {
  try {
    return readNotebook(text);
  } catch (error) {
    return { error: error instanceof Error ? error.message : String(error) };
  }
};

/** A notebook to read: its text, its code, and what the code gave when it last ran. */
export function NotebookViewer(props: {
  name: string;
  text: string;
  /** How its texts draw links, images and diagrams. */
  parts: MarkdownParts;
  place: RefObject<Place | null>;
}) {
  const { scroller, keep } = useScrollPlace(props.place);
  const notebook = read(props.text);
  if ('error' in notebook)
    return (
      <CenteredState
        alert
        message={`This notebook could not be read: ${notebook.error}. Its source shows what it holds.`}
      />
    );
  return (
    <section
      ref={scroller}
      aria-label={props.name}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys scroll it.
      tabIndex={0}
      className="min-h-0 flex-1 overflow-auto px-6 py-5 outline-none focus-visible:ring-[3px] focus-visible:ring-ring/80 focus-visible:ring-inset"
      onScroll={keep}
    >
      <div className="mx-auto max-w-[860px] space-y-5">
        {notebook.cells.map((cell, index) => (
          <NotebookCell
            // biome-ignore lint/suspicious/noArrayIndexKey: a cell is its place in the file.
            key={index}
            cell={cell}
            language={notebook.language}
            parts={props.parts}
          />
        ))}
        {!notebook.cells.length && <CenteredState message="No cells yet." />}
      </div>
    </section>
  );
}

function NotebookCell(props: { cell: Cell; language: string; parts: MarkdownParts }) {
  const { cell, language } = props;
  if (cell.kind === 'markdown')
    return (
      <div className={`${READING} pl-14 [&>:first-child]:mt-0`}>
        <MarkdownView text={cell.text} {...props.parts} />
      </div>
    );
  if (cell.kind === 'raw')
    return <pre className="whitespace-pre-wrap pl-14 font-mono text-xs">{cell.text}</pre>;
  return (
    <div
      data-testid="notebook-code"
      className="grid grid-cols-[3rem_minmax(0,1fr)] gap-x-2 gap-y-2"
    >
      <span className="pt-3 text-right font-mono text-muted-foreground text-xs">
        [{cell.count ?? ' '}]
      </span>
      <ColouredCode
        code={cell.text}
        language={language}
        className="overflow-x-auto rounded-md border bg-muted/40 p-3 font-mono text-xs leading-relaxed"
      />
      {cell.outputs.length > 0 && (
        <div className="col-start-2 min-w-0 space-y-2">
          {cell.outputs.map((output, index) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: an output is its place under its cell.
            <NotebookOutput key={index} output={output} />
          ))}
        </div>
      )}
    </div>
  );
}
