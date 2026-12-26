import type { MoveUnit } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import {
  Bot,
  FileText,
  FolderGit2,
  ListChecks,
  type LucideIcon,
  MessageSquare,
  Quote,
  ScrollText,
  Ticket,
  Zap,
} from 'lucide-react';

/** The three parts of a move (ADR-0047), which its dialogs list under each other. */
export const MOVE_PARTS = [
  { id: 'choose', title: 'Choose what goes, and where' },
  {
    id: 'check',
    title: 'Check it, and copy',
    line: 'The originals stay here, and your code is not touched.',
  },
  { id: 'copied', title: 'Keep both, or remove the originals' },
] as const;

/** Each kind of thing that can move: its icon, its name, and what the summary counts it as. */
const KINDS: Record<string, { icon: LucideIcon; name: string; as?: string }> = {
  project: { icon: FolderGit2, name: 'Project', as: 'project' },
  session: { icon: MessageSquare, name: 'Session', as: 'session' },
  note: { icon: FileText, name: 'Note', as: 'note' },
  import: { icon: FileText, name: 'Imported note', as: 'note' },
  vault: { icon: FileText, name: 'Note', as: 'note' },
  bot: { icon: Bot, name: 'Bot', as: 'bot' },
  automation: { icon: Zap, name: 'Automation', as: 'Automation' },
  receipt: { icon: ScrollText, name: 'Log entry' },
  prompt: { icon: Quote, name: 'Saved prompt' },
  tasks: { icon: ListChecks, name: 'Task list' },
  tickets: { icon: Ticket, name: 'Ticket setting' },
};

export const kindName = (kind: string) => KINDS[kind]?.name ?? kind;
export const kindIcon = (kind: string) => KINDS[kind]?.icon ?? FileText;

/** Why a session stays, whether its terminal is there or gone. */
export const NOT_ENDED =
  'it has not ended. Stop it, or dismiss it if its terminal is gone, then copy again';

/** "a, b and c". */
export const listed = (words: readonly string[]) =>
  words.length < 2 ? words.join('') : `${words.slice(0, -1).join(', ')} and ${words.at(-1)}`;

/** The projects by name, or how many when they are too many to read. */
export const projectWords = (names: readonly string[]) =>
  names.length > 3 ? counted(names.length, 'project') : listed(names);

/** What goes along with the projects: "2 sessions, 3 notes, 1 bot and 4 more, listed below". */
export function alongWords(units: readonly MoveUnit[]) {
  const kinds = units.map(({ kind }) => KINDS[kind]?.as).filter((as) => as !== 'project');
  const count = (as: string | undefined) => kinds.filter((own) => own === as).length;
  const more = count(undefined);
  return listed([
    ...['session', 'note', 'bot', 'Automation']
      .filter((as) => count(as) > 0)
      .map((as) => counted(count(as), as)),
    ...(more > 0 ? [`${more} more, listed below`] : []),
  ]);
}
