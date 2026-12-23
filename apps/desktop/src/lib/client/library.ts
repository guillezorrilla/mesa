import type {
  CompanyLibrary,
  LibraryHost,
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
  'library.start': commandWith<
    { company: string; name: string; host: LibraryHost },
    StartedLibrary
  >(({ company, name, host }) => [
    'library',
    'start',
    `--name=${name}`,
    `--host=${host.toLowerCase()}`,
    '--',
    company,
  ]),
  /** Which account would make which repository; nothing is made. */
  'library.look': commandWith<
    { company: string; name: string; host: LibraryHost },
    { host: LibraryHost; account: string; repository: string }
  >(({ company, name, host }) => [
    'library',
    'start',
    '--look',
    `--name=${name}`,
    `--host=${host.toLowerCase()}`,
    '--',
    company,
  ]),
  'library.invite': command<{ link: string; access: string }>('library', 'invite'),
  'library.skill': commandWith<{ name: string; enabled: boolean }, unknown>(({ name, enabled }) => [
    'library',
    'skill',
    '--enabled',
    String(enabled),
    '--',
    name,
  ]),
  /**
   * Makes an own copy and uses it: the library's text or an earlier version's, with `text` as one of
   * its files, or what is in the folder `from` or in it now, when that is still what `seen` names.
   */
  'library.change': commandWith<
    { skill: string; from?: string; file?: string; text?: string; at?: number; seen?: string },
    { name: string; path: string; used: boolean }
  >(({ skill, from, file, text, at, seen }) => [
    'library',
    'change',
    ...(file === undefined ? [] : [`--file=${file}`, `--text=${text ?? ''}`]),
    ...(from === undefined ? [] : [`--from=${from}`]),
    ...(at === undefined ? [] : ['--at', String(at)]),
    ...(seen === undefined ? [] : [`--seen=${seen}`]),
    '--',
    skill,
  ]),
  /** Beside what would be sent to, or `toUse`, beside what this Mac uses. */
  'library.diff': commandWith<{ skill: string; toUse?: boolean }, OwnCopyDiff>(
    ({ skill, toUse }) => ['library', 'diff', ...(toUse ? ['--to-use'] : []), '--', skill],
  ),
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
