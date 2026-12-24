import type { MachineMovePart, MachineMovePlan } from '@mesa/core';
import { listed } from '@/features/profile/move/moveWords';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';

/** A key as an id of its own: a project's name may hold a space, and another an underscore there. */
export const idOf = (key: string) =>
  `move-${key.replace(/[^a-zA-Z0-9-]/g, (char) => `_${char.charCodeAt(0).toString(16)}_`)}`;

const kinds = (part: MachineMovePart) =>
  part === 'sessions' ? ['session'] : ['setting', 'prompt', 'skill', 'bot', 'automation'];

/** What goes, a row for each project and one for each other part. */
export function going(plan: MachineMovePlan): { key: string; title: string; line: string }[] {
  const of = (part: MachineMovePart) => plan.goes.filter(({ kind }) => kinds(part).includes(kind));
  const sessions = of('sessions').map(({ title }) => title);
  const settings = of('settings');
  const some =
    sessions.length > 3 ? [...sessions.slice(0, 3), `${sessions.length - 3} more`] : sessions;
  return [
    ...plan.goes
      .filter(({ kind }) => kind === 'project')
      .map(({ key, title, to }) => ({
        key,
        title: `Project ${title}`,
        line: `The whole folder with its history, and changes that are not committed yet${to ? `, in ${to}` : ''}.`,
      })),
    ...(plan.vault.state === 'goes'
      ? [
          {
            key: 'vault',
            title: 'Vault',
            line: `Every note, with its links. Whoever can read the disk of ${plan.machine} can read them.`,
          },
        ]
      : []),
    ...(settings.length
      ? [
          {
            key: 'settings',
            title: 'Settings, prompts, skills, bots and automations',
            line: 'Bots arrive paused and automations off.',
          },
        ]
      : []),
    ...(sessions.length
      ? [
          {
            key: 'sessions',
            title: 'Sessions that are not running',
            line: `${listed(some)}. You can go on with them there.`,
          },
        ]
      : []),
  ];
}

/** The parts of a copy in the order they go, by the name its progress gives them. */
export const parts = ({ projects, without }: Pick<MachineMoveChoice, 'projects' | 'without'>) => [
  ...(without.includes('vault') ? [] : [{ at: 'vault', title: 'Vault' }]),
  ...(without.includes('sessions') ? [] : [{ at: 'session', title: 'Chats of sessions' }]),
  ...projects.map((name) => ({ at: `project:${name}`, title: `Project ${name}` })),
  { at: 'settings', title: 'Settings and lists' },
];
