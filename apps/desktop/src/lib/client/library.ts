import type {
  CompanyLibrary,
  LibraryInvitation,
  LibraryVersion,
  OwnCopyDiff,
  StartedLibrary,
} from '@mesa/core';
import { command, commandWith } from './spec';

/** The profile's Company library (CONTEXT.md). */
export const libraryCommands = {
  /** Looks for a newer version and uses it when it passes every check. */
  'library.take': command<CompanyLibrary>('library', 'take'),
  'library.status': command<CompanyLibrary>('library', 'status'),
  /** Without `yes` it only says what joining means. */
  'library.join': commandWith<{ invitation: string; yes?: boolean }, LibraryInvitation>(
    ({ invitation, yes }) => ['library', 'join', ...(yes ? ['--yes'] : []), '--', invitation],
  ),
  'library.leave': command<{ left: boolean; name: string }>('library', 'leave'),
  'library.start': commandWith<{ company: string; name: string }, StartedLibrary>(
    ({ company, name }) => ['library', 'start', `--name=${name}`, '--', company],
  ),
  'library.invite': command<{ link: string; access: string }>('library', 'invite'),
  'library.skill': commandWith<{ name: string; enabled: boolean }, unknown>(({ name, enabled }) => [
    'library',
    'skill',
    '--enabled',
    String(enabled),
    '--',
    name,
  ]),
  /** Makes an own copy, or saves `text` as one of its files or an earlier version's, and uses it. */
  'library.change': commandWith<
    { skill: string; file?: string; text?: string; at?: number },
    { name: string; path: string; used: boolean }
  >(({ skill, file, text, at }) => [
    'library',
    'change',
    ...(file === undefined ? [] : [`--file=${file}`, `--text=${text ?? ''}`]),
    ...(at === undefined ? [] : ['--at', String(at)]),
    '--',
    skill,
  ]),
  'library.diff': commandWith<{ skill: string }, OwnCopyDiff>(({ skill }) => [
    'library',
    'diff',
    '--',
    skill,
  ]),
  'library.drop': commandWith<{ skill: string }, unknown>(({ skill }) => [
    'library',
    'drop',
    '--',
    skill,
  ]),
  /** `seen` is the id of the difference the person read. */
  'library.propose': commandWith<
    { skill: string; seen: string; title: string; why: string },
    { number: number; url: string }
  >(({ skill, seen, title, why }) => [
    'library',
    'propose',
    `--seen=${seen}`,
    ...(title ? [`--title=${title}`] : []),
    `--why=${why}`,
    '--',
    skill,
  ]),
  'library.history': commandWith<{ skill: string }, { versions: LibraryVersion[] }>(({ skill }) => [
    'library',
    'history',
    '--',
    skill,
  ]),
};
