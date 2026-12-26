import type { CompanyNote, NoteProposalLook } from '@mesa/core';
import { commandWith } from '../spec';
import { type ProposalWords, proposalArgs, type SentProposal } from './library';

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
  'library.proposeNote': commandWith<Proposal & ProposalWords, SentProposal>((args) => [
    ...proposing(args),
    ...proposalArgs(args, args.note),
  ]),
};

const proposing = ({ text, to }: Proposal) => [
  'library',
  'propose-note',
  ...(text === undefined ? [] : [`--text=${text}`]),
  ...(to === undefined ? [] : [`--to=${to}`]),
];
