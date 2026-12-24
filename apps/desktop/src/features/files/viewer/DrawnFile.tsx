import { nameOf } from '@/lib/text/path';
import { drawnAs } from '../drawnAs';
import { useModelText } from '../rendered/useModelText';
import { useTextParts } from '../rendered/useTextParts';
import type { FileBuffer } from '../tabs/buffer';
import type { FileTabs } from '../tabs/fileTabs';
import type { FileTab } from '../tabs/tab';
import { ImageCanvas } from './ImageCanvas';
import { DiagramViewer, NotebookViewer, TableViewer } from './lazyViewers';
import { keptAs } from './useViewerActions';
import { ViewerActions } from './ViewerActions';

/** A text file as what it stands for: a picture, a table, a diagram or a notebook. It never writes the file. */
export function DrawnFile(props: {
  tabs: FileTabs;
  tab: FileTab;
  project: string;
  buffer: FileBuffer;
  onWebLink?: (url: string) => void;
}) {
  const { tabs, tab, project } = props;
  const { checkout, path } = tab;
  const text = useModelText(props.buffer.model);
  const parts = useTextParts({
    project,
    file: { checkout, path },
    onOpen: (opened) => void tabs.open({ checkout, path: opened }),
    onWebLink: props.onWebLink,
  });
  const where = { project, checkout, path };
  const shared = {
    name: nameOf(path),
    text,
    file: keptAs(where),
    place: tabs.place(tab.id),
  };
  switch (drawnAs(path)) {
    case 'image':
      return (
        // From its text, so an edit shows before it is saved.
        <ImageCanvas
          name={shared.name}
          image={{ type: 'image/svg+xml', text }}
          size={new Blob([text]).size}
          file={shared.file}
          place={shared.place}
        >
          <ViewerActions file={where} copies />
        </ImageCanvas>
      );
    case 'table':
      return (
        <TableViewer {...where} revision={tab.revision} dirty={tab.dirty} place={shared.place} />
      );
    case 'diagram':
      return <DiagramViewer {...shared} />;
    case 'notebook':
      return <NotebookViewer {...shared} parts={parts} />;
    default:
      return null;
  }
}
