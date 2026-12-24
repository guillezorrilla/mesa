import type { MachineMovePart } from '@mesa/core';
import { listed } from '@/features/profile/move/moveWords';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';

/** A key as an id of its own: a project's name may hold a space, and another an underscore there. */
export const idOf = (key: string) =>
  `move-${key.replace(/[^a-zA-Z0-9-]/g, (char) => `_${char.charCodeAt(0).toString(16)}_`)}`;

/** The parts beside the projects, as they are named in a line and in the list. */
export const PARTS: readonly {
  part: MachineMovePart;
  title: string;
  line: string;
}[] = [
  {
    part: 'sessions',
    title: 'Sessions',
    line: 'With their chats. One that is running stays here until it ends.',
  },
  {
    part: 'settings',
    title: 'Bots, automations and settings',
    line: 'With prompts and skills. They arrive paused, so nothing runs twice.',
  },
  { part: 'vault', title: 'Notes', line: 'The whole vault.' },
];

/** "sessions, bots, automations and settings, notes": those that go. */
export const partsLine = (without: readonly MachineMovePart[]) =>
  PARTS.filter(({ part }) => !without.includes(part))
    .map(({ title }) => title.toLowerCase())
    .join(', ');

export const projectsLine = ({ projects }: Pick<MachineMoveChoice, 'projects'>) =>
  projects.length === 1 ? `project ${projects[0]}` : `${projects.length} projects`;

/** What to sign in to again there, in a sentence. */
export const connectLine = (name: string, connect: readonly string[]) =>
  connect.length
    ? `To connect again on ${name}: ${listed(connect)}.`
    : `${name} has sign-ins of its own.`;
