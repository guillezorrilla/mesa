import type {
  BrowserAnnotationInput,
  BrowserAnnotationPreview,
  ListedNote,
  NotesSent,
  ReviewDelivery,
  ReviewNote,
  SessionResponses,
} from '@mesa/core';
import { commandWith } from '../spec';

type BrowserSelection = BrowserAnnotationInput & { id: string };
const browserSelectionFlags = (selection: Omit<BrowserSelection, 'comment'>) => [
  `--url=${selection.url}`,
  `--title=${selection.title}`,
  `--selector=${selection.selector}`,
  `--text=${selection.text}`,
  `--selection-profile=${selection.profile}`,
];
const browserFlags = (selection: BrowserSelection) => [
  ...browserSelectionFlags(selection),
  `--comment=${selection.comment}`,
];
/** Review commands: a session's replies, its diff's notes, and a page in the browser panel sent to it. */
export const reviewCommands = {
  'browser.external': commandWith<{ url: string }, { url: string; opened: true }>(({ url }) => [
    'browser',
    'external',
    '--',
    url,
  ]),
  'review.responses': commandWith<{ id: string }, SessionResponses>(({ id }) => [
    'review',
    'responses',
    '--',
    id,
  ]),
  'browser.annotatePreview': commandWith<BrowserSelection, BrowserAnnotationPreview>(
    (selection) => ['browser', 'annotate-preview', ...browserFlags(selection), '--', selection.id],
  ),
  'browser.select': commandWith<
    Omit<BrowserSelection, 'comment'> & { ownerPid: number; ownerSocket: string },
    { source: string; revision: string }
  >((selection) => [
    'browser',
    'select',
    ...browserSelectionFlags(selection),
    '--owner-pid',
    String(selection.ownerPid),
    '--owner-socket',
    selection.ownerSocket,
    '--',
    selection.id,
  ]),
  'browser.clear': commandWith<{ id: string }, { cleared: boolean }>(({ id }) => [
    'browser',
    'clear',
    '--',
    id,
  ]),
  'browser.annotateSend': commandWith<
    BrowserSelection & { source: string; revision: string; yes?: boolean },
    ReviewDelivery
  >((selection) => [
    'browser',
    'annotate-send',
    '--no-from',
    ...browserFlags(selection),
    '--source',
    selection.source,
    '--revision',
    selection.revision,
    ...(selection.yes ? ['--yes'] : []),
    '--',
    selection.id,
  ]),
  'review.notes': commandWith<{ id: string }, ListedNote[]>(({ id }) => [
    'review',
    'notes',
    '--',
    id,
  ]),
  'review.notesAdd': commandWith<
    { id: string; path: string; line: number; end?: number; text: string },
    ReviewNote
  >(({ id, path, line, end, text }) => [
    'review',
    'notes',
    'add',
    `--path=${path}`,
    `--line=${line}`,
    ...(end === undefined ? [] : [`--end=${end}`]),
    `--text=${text}`,
    '--',
    id,
  ]),
  'review.notesEdit': commandWith<{ id: string; note: string; text: string }, ReviewNote>(
    ({ id, note, text }) => ['review', 'notes', 'edit', `--text=${text}`, '--', id, note],
  ),
  'review.notesRemove': commandWith<{ id: string; note: string }, { id: string }>(
    ({ id, note }) => ['review', 'notes', 'remove', '--', id, note],
  ),
  'review.notesResolve': commandWith<{ id: string; note: string }, { id: string }>(
    ({ id, note }) => ['review', 'notes', 'resolve', '--', id, note],
  ),
  'review.notesClear': commandWith<{ id: string }, { removed: string[] }>(({ id }) => [
    'review',
    'notes',
    'clear',
    '--',
    id,
  ]),
  'review.notesSend': commandWith<
    { id: string; path?: string; to?: string; yes?: boolean },
    NotesSent
  >(({ id, path, to, yes }) => [
    'review',
    'notes',
    'send',
    '--no-from',
    ...(path ? [`--path=${path}`] : []),
    ...(to ? [`--to=${to}`] : []),
    ...(yes ? ['--yes'] : []),
    '--',
    id,
  ]),
};
