import type {
  FileChange,
  FileHead,
  FileLink,
  FileListing,
  FileLook,
  FileMatches,
  FileOpened,
  FilePreview,
  FileSearch,
  FilesFound,
  FileTable,
  FoundEditor,
  ShownFile,
  TableDelimiter,
  WorkspaceFile,
} from '@mesa/core';
import { command, commandWith, commandWithStdin, type Recorded } from '../spec';

/** What to search a checkout's text for, and where: globs with commas between, `!` before one to leave out. */
export type TextQuery = {
  project: string;
  checkout?: string;
  query: string;
  regex: boolean;
  case: boolean;
  word: boolean;
  within?: string;
};

/** Which rows of a table to read; `sort` is a column, from 1. */
export type TableQuery = {
  project: string;
  checkout?: string;
  path: string;
  delimiter?: TableDelimiter;
  sort?: number;
  descending?: boolean;
  filter?: string;
  from: number;
  rows: number;
};

const at = (checkout?: string) => (checkout ? ['--checkout', checkout] : []);

/** Files commands over a project's checkout. */
export const filesCommands = {
  'files.list': commandWith<{ project: string; checkout?: string; folders: string[] }, FileListing>(
    ({ project, checkout, folders }) => [
      'files',
      'list',
      ...at(checkout),
      '--',
      project,
      ...folders,
    ],
  ),
  /** The tree's filter: `files.find` with each file as the tree lists it. */
  'files.filter': commandWith<{ project: string; checkout?: string; filter: string }, FileMatches>(
    ({ project, checkout, filter }) => [
      'files',
      'list',
      ...at(checkout),
      `--filter=${filter}`,
      '--',
      project,
    ],
  ),
  'files.show': commandWith<
    {
      project: string;
      checkout?: string;
      path: string;
      anySize?: boolean;
      rev?: string;
      known?: string;
    },
    ShownFile
  >(({ project, checkout, path, anySize, rev, known }) => [
    'files',
    'show',
    ...at(checkout),
    ...(rev ? ['--rev', rev] : []),
    ...(known ? ['--known', known] : []),
    ...(anySize ? ['--any-size'] : []),
    '--',
    project,
    path,
  ]),
  'files.table': commandWith<TableQuery, FileTable>(
    ({ project, checkout, path, delimiter, sort, descending, filter, from, rows }) => [
      'files',
      'table',
      ...at(checkout),
      ...(delimiter ? ['--delimiter', delimiter] : []),
      ...(sort ? ['--sort', String(sort)] : []),
      ...(descending ? ['--descending'] : []),
      ...(filter ? [`--filter=${filter}`] : []),
      '--from',
      String(from),
      '--rows',
      String(rows),
      '--',
      project,
      path,
    ],
  ),
  /** What an HTML file shown in the browser may load; Rust asks for the files themselves. */
  'files.preview': commandWith<{ project: string; checkout?: string; path: string }, FilePreview>(
    ({ project, checkout, path }) => ['files', 'preview', ...at(checkout), '--', project, path],
  ),
  /** The file itself on the clipboard, or with `image` its picture. */
  'files.copy': commandWith<
    { project: string; checkout?: string; path: string; image?: boolean },
    { path: string }
  >(({ project, checkout, path, image }) => [
    'files',
    'copy',
    ...at(checkout),
    ...(image ? ['--image'] : []),
    '--',
    project,
    path,
  ]),
  'files.reveal': commandWith<
    { project: string; checkout?: string; path: string },
    { path: string }
  >(({ project, checkout, path }) => ['files', 'reveal', ...at(checkout), '--', project, path]),
  'files.launch': commandWith<
    { project: string; checkout?: string; path: string },
    { path: string }
  >(({ project, checkout, path }) => ['files', 'launch', ...at(checkout), '--', project, path]),
  'files.import': commandWith<
    { project: string; checkout?: string; folder: string; sources: string[] },
    Recorded<{ paths: string[] }>
  >(({ project, checkout, folder, sources }) => [
    'files',
    'import',
    ...at(checkout),
    `--folder=${folder}`,
    '--',
    project,
    ...sources,
  ]),
  /** The files a few letters fit; `skipIgnored` answers without waiting for those git ignores. */
  'files.find': commandWith<
    { project: string; checkout?: string; query: string; skipIgnored?: boolean },
    FilesFound
  >(({ project, checkout, query, skipIgnored }) => [
    'files',
    'find',
    ...at(checkout),
    ...(skipIgnored ? ['--skip-ignored'] : []),
    '--',
    project,
    query,
  ]),
  /** The lines that hold a text; one under a name in `latest` ends the last under it. */
  'files.search': commandWith<TextQuery & { latest: string }, FileSearch>(
    ({ project, checkout, query, regex, case: exact, word, within, latest }) => [
      'files',
      'search',
      ...at(checkout),
      ...(regex ? ['--regex'] : []),
      ...(exact ? ['--case'] : []),
      ...(word ? ['--word'] : []),
      ...(within ? [`--in=${within}`] : []),
      `--latest=${latest}`,
      '--',
      project,
      query,
    ],
  ),
  'files.read': commandWith<
    { project: string; checkout?: string; path: string; line?: number },
    WorkspaceFile & { targetLine?: number }
  >(({ project, checkout, path, line }) => [
    'files',
    'read',
    ...at(checkout),
    ...(line ? ['--line', String(line)] : []),
    '--',
    project,
    path,
  ]),
  /** `files.read` for a caller that holds revision `known`: its text only when that changed. */
  'files.look': commandWith<
    { project: string; checkout?: string; path: string; known: string },
    FileLook
  >(({ project, checkout, path, known }) => [
    'files',
    'read',
    ...at(checkout),
    '--known',
    known,
    '--',
    project,
    path,
  ]),
  /** The file as the last commit has it. */
  'files.head': commandWith<{ project: string; checkout?: string; path: string }, FileHead>(
    ({ project, checkout, path }) => [
      'files',
      'read',
      '--head',
      ...at(checkout),
      '--',
      project,
      path,
    ],
  ),
  /** Opens a file where the setting says, or says it is the app's to open (`in`). */
  'files.open': commandWith<
    {
      project: string;
      checkout?: string;
      path: string;
      line?: number;
      in?: 'mesa' | 'external';
      other?: boolean;
    },
    FileOpened
  >(({ project, checkout, path, line, in: place, other }) => [
    'files',
    'open',
    '--decide',
    ...at(checkout),
    ...(line ? ['--line', String(line)] : []),
    ...(place ? ['--in', place] : []),
    ...(other ? ['--other'] : []),
    '--',
    project,
    path,
  ]),
  'files.link': commandWith<{ session: string; target: string }, FileLink>(
    ({ session, target }) => ['files', 'link', '--', session, target],
  ),
  'files.editors': command<{ editors: FoundEditor[] }>('files', 'editors'),
  // On stdin, as a file can be more than one argument holds.
  'files.write': commandWithStdin<
    { project: string; checkout?: string; path: string; text: string; revision: string },
    Recorded<FileChange>
  >(
    ({ project, checkout, path, revision }) => [
      'files',
      'write',
      ...at(checkout),
      '--revision',
      revision,
      '--',
      project,
      path,
    ],
    ({ text }) => text,
  ),
  'files.create': commandWith<
    { project: string; checkout?: string; path: string; folder?: boolean },
    Recorded<FileChange>
  >(({ project, checkout, path, folder }) => [
    'files',
    'create',
    ...at(checkout),
    ...(folder ? ['--folder'] : []),
    '--',
    project,
    path,
  ]),
  'files.rename': commandWith<
    { project: string; checkout?: string; from: string; path: string; revision?: string },
    Recorded<FileChange>
  >(({ project, checkout, from, path, revision }) => [
    'files',
    'rename',
    ...at(checkout),
    ...(revision ? ['--revision', revision] : []),
    '--',
    project,
    from,
    path,
  ]),
  'files.delete': commandWith<
    { project: string; checkout?: string; path: string; revision?: string },
    Recorded<FileChange>
  >(({ project, checkout, path, revision }) => [
    'files',
    'delete',
    ...at(checkout),
    ...(revision ? ['--revision', revision] : []),
    '--',
    project,
    path,
  ]),
};
