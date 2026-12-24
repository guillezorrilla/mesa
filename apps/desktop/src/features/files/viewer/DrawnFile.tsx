import { Suspense } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { nameOf } from '@/features/git/changes/gitChanges';
import { type Drawn, drawnAs } from '../drawnAs';
import { useModelText } from '../rendered/useModelText';
import { useTextParts } from '../rendered/useTextParts';
import type { FileBuffer } from '../tabs/buffer';
import type { FileTabs } from '../tabs/fileTabs';
import type { FileTab } from '../tabs/tab';
import { DiagramViewer, NotebookViewer, TableViewer } from './lazyViewers';
import { SvgViewer } from './SvgViewer';
import { ViewerActions } from './ViewerActions';

type DrawnProps = {
  tabs: FileTabs;
  tab: FileTab;
  project: string;
  buffer: FileBuffer;
  onWebLink?: (url: string) => void;
};

/** A text file as what it stands for: a picture, a table, a diagram or a notebook. It never writes the file. */
export function DrawnFile(props: DrawnProps) {
  return (
    <Suspense fallback={<CenteredState message="Opening the file..." />}>
      <Viewer {...props} drawn={drawnAs(props.tab.path)} />
    </Suspense>
  );
}

function Viewer(props: DrawnProps & { drawn?: Drawn }) {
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
    file: [project, checkout, path].join(':'),
    place: tabs.place(tab.id),
  };
  switch (props.drawn) {
    case 'image':
      return (
        <SvgViewer {...shared}>
          <ViewerActions file={where} copies />
        </SvgViewer>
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
