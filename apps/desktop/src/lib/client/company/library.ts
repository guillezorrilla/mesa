import type {
  CompanyLibrary,
  GivenAccess,
  LibraryAccess,
  LibraryHost,
  LibraryInvitation,
  LibraryLook,
  LibraryPerson,
  LibraryVersion,
  MovedLibrary,
  OwnCopyDiff,
  StartedLibrary,
} from '@mesa/core';
import { command, commandWith } from '../spec';

type NewLibrary = { company: string; name: string; host: LibraryHost };
export type WouldMake = { host: LibraryHost; account: string; repository: string };
const started = ({ company, name, host }: NewLibrary, more: string[]) => [
  'library',
  'start',
  ...more,
  `--name=${name}`,
  `--host=${host.toLowerCase()}`,
  '--',
  company,
];

export type SentProposal = { number: number; url: string };
/** `seen` is the id of what the person read. */
export type ProposalWords = { seen: string; title: string; why: string };
/** The end of the argv that proposes `what`. */
export const proposalArgs = ({ seen, title, why }: ProposalWords, what: string) => [
  `--seen=${seen}`,
  ...(title ? [`--title=${title}`] : []),
  `--why=${why}`,
  '--',
  what,
];

/** The profile's Company library (CONTEXT.md). */
export const libraryCommands = {
  /** Looks for a newer version and uses it when it passes every check. */
  'library.take': command<CompanyLibrary>('library', 'take'),
  'library.status': command<CompanyLibrary>('library', 'status'),
  /** Without `yes` it only says what joining means; `place` is the new one of a library that moved. */
  'library.join': commandWith<
    { invitation: string; yes?: boolean; place?: string },
    LibraryInvitation
  >(({ invitation, yes, place }) => [
    'library',
    'join',
    ...(yes ? ['--yes'] : []),
    ...(place ? [`--new-place=${place}`] : []),
    '--',
    invitation,
  ]),
  'library.leave': command<{ left: boolean; name: string; links: string[] }>('library', 'leave'),
  /** `from` is a repository whose ready Skills are copied into it. */
  'library.start': commandWith<NewLibrary & { from?: string }, StartedLibrary>(
    ({ from, ...args }) => started(args, from ? [`--from=${from}`] : []),
  ),
  /** Which account would make which repository; nothing is made. */
  'library.start.look': commandWith<NewLibrary, WouldMake>((args) => started(args, ['--look'])),
  /** What Skills a repository has already; nothing is changed. */
  'library.look': commandWith<{ repository: string }, LibraryLook>(({ repository }) => [
    'library',
    'look',
    '--',
    repository,
  ]),
  /** Opens the pull request that makes a repository the library, or with `merged` uses it. */
  'library.adopt': commandWith<
    { repository: string; name: string; merged?: boolean },
    { adopted: boolean }
  >(({ repository, name, merged }) => [
    'library',
    'adopt',
    ...(merged ? ['--merged'] : []),
    `--name=${name}`,
    '--',
    repository,
  ]),
  /** Copies the library to the other host, for `company` there. */
  'library.move': commandWith<{ company: string }, MovedLibrary>(({ company }) => [
    'library',
    'move',
    '--',
    company,
  ]),
  'library.move.look': commandWith<{ company: string }, { account: string; to: string }>(
    ({ company }) => ['library', 'move', '--look', '--', company],
  ),
  /** Who can open the library's repository. */
  'library.access': command<LibraryAccess>('library', 'access'),
  'library.find': commandWith<{ text: string }, { people: LibraryPerson[] }>(({ text }) => [
    'library',
    'find-people',
    '--',
    text,
  ]),
  /** An email address is only invited with `yes`: without it, what that means is said. */
  'library.give': commandWith<{ who: string; can?: 'use' | 'change'; yes?: boolean }, GivenAccess>(
    ({ who, can, yes }) => [
      'library',
      'give-access',
      ...(can ? [`--can=${can}`] : []),
      ...(yes ? ['--yes'] : []),
      '--',
      who,
    ],
  ),
  'library.end': commandWith<{ who: string }, unknown>(({ who }) => [
    'library',
    'end-access',
    '--',
    who,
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
  'library.propose': commandWith<{ skill: string } & ProposalWords, SentProposal>(
    ({ skill, ...words }) => ['library', 'propose', ...proposalArgs(words, skill)],
  ),
  'library.history': commandWith<
    { skill: string },
    { versions: LibraryVersion[]; missing?: string }
  >(({ skill }) => ['library', 'history', '--', skill]),
};
