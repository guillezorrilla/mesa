import { lazy } from 'react';

// Each comes with the first file of its kind, so the app starts without it.
export const PdfViewer = lazy(() =>
  import('./pdf/PdfViewer').then((module) => ({ default: module.PdfViewer })),
);
export const MediaViewer = lazy(() =>
  import('./media/MediaViewer').then((module) => ({ default: module.MediaViewer })),
);
export const TableViewer = lazy(() =>
  import('./table/TableViewer').then((module) => ({ default: module.TableViewer })),
);
export const DiagramViewer = lazy(() =>
  import('./diagram/DiagramViewer').then((module) => ({ default: module.DiagramViewer })),
);
/** A diagram in a text. */
export const InlineDiagram = lazy(() =>
  import('./diagram/InlineDiagram').then((module) => ({ default: module.InlineDiagram })),
);
export const NotebookViewer = lazy(() =>
  import('./notebook/NotebookViewer').then((module) => ({ default: module.NotebookViewer })),
);
/** An open file that is not text. */
export const FileViewer = lazy(() =>
  import('./FileViewer').then((module) => ({ default: module.FileViewer })),
);
/** A text file as what it stands for. */
export const DrawnFile = lazy(() =>
  import('./DrawnFile').then((module) => ({ default: module.DrawnFile })),
);
export const ImageCanvas = lazy(() =>
  import('./ImageCanvas').then((module) => ({ default: module.ImageCanvas })),
);
