import type { CompanyNote, NoteProposalLook } from '@mesa/core';
import { commandWith } from './spec';

/** `text` is sent in place of the note's own, and `to` is its place in the company's vault. */
type Proposal = { note: string; text?: string; to?: string };

/** The notes of the profile's Company library (CONTEXT.md). */
export const libraryNoteCommands = {
  'library.note': commandWith<{ path: string }, CompanyNote>(({ path }) => [
    'vault',
    'read',
    '--',
    path,
  ]),
  /** What would leave this Mac, with nothing sent. */
  'library.proposeNoteCheck': commandWith<Proposal, NoteProposalLook>((args) => [
    ...proposing(args),
    '--check',
    '--',
    args.note,
  ]),
  'library.proposeNote': commandWith<
    Proposal & { seen: string; title: string; why: string },
    { number: number; url: string }
  >(({ seen, title, why, ...args }) => [
    ...proposing(args),
    `--seen=${seen}`,
    ...(title ? [`--title=${title}`] : []),
    `--why=${why}`,
    '--',
    args.note,
  ]),
};

const proposing = ({ text, to }: Proposal) => [
  'library',
  'propose-note',
  ...(text === undefined ? [] : [`--text=${text}`]),
  ...(to === undefined ? [] : [`--to=${to}`]),
];
