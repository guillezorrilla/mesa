import type {
  FileChange,
  FileHead,
  FileLink,
  FileLook,
  FileOpened,
  FileSearch,
  FileTree,
  FoundEditor,
  WorkspaceFile,
} from '@mesa/core';
import { command, commandWith, commandWithStdin, type Recorded } from '../spec';

/** Files commands over a project's checkout. */
export const filesCommands = {
  'files.tree': commandWith<{ project: string; checkout?: string }, FileTree>(
    ({ project, checkout }) => [
      'files',
      'tree',
      ...(checkout ? ['--checkout', checkout] : []),
      '--',
      project,
    ],
  ),
  'files.search': commandWith<
    { project: string; checkout?: string; query: string; content?: boolean },
    FileSearch
  >(({ project, checkout, query, content }) => [
    'files',
    'search',
    ...(checkout ? ['--checkout', checkout] : []),
    ...(content ? ['--content'] : []),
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
    ...(checkout ? ['--checkout', checkout] : []),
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
    ...(checkout ? ['--checkout', checkout] : []),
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
      ...(checkout ? ['--checkout', checkout] : []),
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
    ...(checkout ? ['--checkout', checkout] : []),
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
      ...(checkout ? ['--checkout', checkout] : []),
      '--revision',
      revision,
      '--',
      project,
      path,
    ],
    ({ text }) => text,
  ),
  'files.create': commandWith<
    { project: string; checkout?: string; path: string; text?: string },
    Recorded<FileChange>
  >(({ project, checkout, path, text }) => [
    'files',
    'create',
    ...(checkout ? ['--checkout', checkout] : []),
    `--text=${text ?? ''}`,
    '--',
    project,
    path,
  ]),
  'files.rename': commandWith<
    { project: string; checkout?: string; from: string; path: string; revision: string },
    Recorded<FileChange>
  >(({ project, checkout, from, path, revision }) => [
    'files',
    'rename',
    ...(checkout ? ['--checkout', checkout] : []),
    '--revision',
    revision,
    '--',
    project,
    from,
    path,
  ]),
  'files.delete': commandWith<
    { project: string; checkout?: string; path: string; revision: string },
    Recorded<FileChange>
  >(({ project, checkout, path, revision }) => [
    'files',
    'delete',
    ...(checkout ? ['--checkout', checkout] : []),
    '--revision',
    revision,
    '--',
    project,
    path,
  ]),
};
