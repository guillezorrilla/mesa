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
export const NotebookViewer = lazy(() =>
  import('./notebook/NotebookViewer').then((module) => ({ default: module.NotebookViewer })),
);
