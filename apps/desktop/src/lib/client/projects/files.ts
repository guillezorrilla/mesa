import type {
  Checkout,
  FileChange,
  FileLink,
  FileListing,
  FileMatches,
  FileSearch,
  ShownFile,
  WorkspaceFile,
} from '@mesa/core';
import { commandWith, type Recorded } from '../spec';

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
  'files.find': commandWith<{ project: string; checkout?: string; filter: string }, FileMatches>(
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
    { project: string; checkout?: string; path: string; anySize?: boolean },
    ShownFile
  >(({ project, checkout, path, anySize }) => [
    'files',
    'show',
    ...at(checkout),
    ...(anySize ? ['--any-size'] : []),
    '--',
    project,
    path,
  ]),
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
  'files.search': commandWith<
    { project: string; checkout?: string; query: string; content?: boolean; folder?: string },
    FileSearch
  >(({ project, checkout, query, content, folder }) => [
    'files',
    'search',
    ...at(checkout),
    ...(content ? ['--content'] : []),
    ...(folder ? [`--folder=${folder}`] : []),
    '--',
    project,
    query,
  ]),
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
  'files.open': commandWith<
    { project: string; checkout?: string; path: string; line?: number },
    Recorded<{ checkout: Checkout; path: string; line: number; opened: boolean }>
  >(({ project, checkout, path, line }) => [
    'files',
    'open',
    ...at(checkout),
    ...(line ? ['--line', String(line)] : []),
    '--',
    project,
    path,
  ]),
  'files.link': commandWith<{ session: string; target: string }, FileLink>(
    ({ session, target }) => ['files', 'link', '--', session, target],
  ),
  'files.write': commandWith<
    { project: string; checkout?: string; path: string; text: string; revision: string },
    Recorded<FileChange>
  >(({ project, checkout, path, text, revision }) => [
    'files',
    'write',
    ...at(checkout),
    `--text=${text}`,
    '--revision',
    revision,
    '--',
    project,
    path,
  ]),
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
