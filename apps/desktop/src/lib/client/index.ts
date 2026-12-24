import type { Result } from '@mesa/core';
import { automationsCommands } from './bots/automations';
import { botsCommands } from './bots/bots';
import { botWorkCommands } from './bots/botWork';
import { slackCommands } from './bots/slack';
import { auditCommands } from './company/audit';
import { companyCommands } from './company/company';
import { libraryCommands } from './company/library';
import { libraryBotCommands } from './company/libraryBots';
import { libraryNoteCommands } from './company/libraryNotes';
import { signInCommands } from './company/signIn';
import { aboutCommands } from './mesa/about';
import { doctorCommands } from './mesa/doctor';
import { feedbackCommands } from './mesa/feedback';
import { installsCommands } from './mesa/installs';
import { machineMovesCommands } from './mesa/machineMoves';
import { machinesCommands } from './mesa/machines';
import { updateCommands } from './mesa/update';
import { decisionsCommands } from './profile/decisions';
import { impactCommands } from './profile/impact';
import { movesCommands } from './profile/moves';
import { notificationsCommands } from './profile/notifications';
import { phoneCommands } from './profile/phone';
import { settingsCommands } from './profile/settings';
import { usageCommands } from './profile/usage';
import { vaultCommands } from './profile/vault';
import { filesCommands } from './projects/files';
import { gitCommands } from './projects/git';
import { instructionsCommands } from './projects/instructions';
import { logsCommands } from './projects/logs';
import { projectsCommands } from './projects/projects';
import { prsCommands } from './projects/prs';
import { skillsCommands } from './projects/skills';
import { worktreesCommands } from './projects/worktrees';
import { gatesCommands } from './sessions/gates';
import { reviewCommands } from './sessions/review';
import { sessionsCommands } from './sessions/sessions';
import { shareCommands } from './sessions/share';
import { slashCommandsCommands } from './sessions/slash';
import { tasksCommands } from './sessions/tasks';
import { importsCommands } from './sources/imports';
import { sourcesCommands } from './sources/sources';
import { ticketsCommands } from './sources/tickets';
import type { Spec } from './spec';

/**
 * Sends one mesa argv, with `stdin` on its stdin when given (a secret, never argv), and resolves
 * with the envelope it printed. The seam between the renderer and the CLI.
 */
export type Bridge = (args: string[], stdin?: string) => Promise<unknown>;

/** Every command the app runs: its mesa argv and the type of its data. The client adds --json. */
const COMMANDS = {
  ...aboutCommands,
  ...auditCommands,
  ...movesCommands,
  ...automationsCommands,
  ...botsCommands,
  ...botWorkCommands,
  ...companyCommands,
  ...decisionsCommands,
  ...sessionsCommands,
  ...shareCommands,
  ...signInCommands,
  ...libraryCommands,
  ...libraryBotCommands,
  ...libraryNoteCommands,
  ...logsCommands,
  ...machinesCommands,
  ...machineMovesCommands,
  ...reviewCommands,
  ...projectsCommands,
  ...filesCommands,
  ...gitCommands,
  ...impactCommands,
  ...worktreesCommands,
  ...skillsCommands,
  ...slackCommands,
  ...slashCommandsCommands,
  ...instructionsCommands,
  ...phoneCommands,
  ...sourcesCommands,
  ...importsCommands,
  ...ticketsCommands,
  ...prsCommands,
  ...vaultCommands,
  ...settingsCommands,
  ...notificationsCommands,
  ...tasksCommands,
  ...gatesCommands,
  ...doctorCommands,
  ...feedbackCommands,
  ...installsCommands,
  ...usageCommands,
  ...updateCommands,
};

export type CommandName = keyof typeof COMMANDS;
export type DataOf<K extends CommandName> = (typeof COMMANDS)[K] extends { data?: infer D }
  ? D
  : never;
type ArgsOf<K extends CommandName> = (typeof COMMANDS)[K] extends {
  argv: (args: infer A) => string[];
}
  ? A
  : never;
/** Commands without arguments take none; the others require theirs. */
export type CallArgs<K extends CommandName> = [ArgsOf<K>] extends [undefined] ? [] : [ArgsOf<K>];

export function createClient(bridge: Bridge) {
  return {
    /** Resolves with the envelope; rejects only when mesa printed none (see run_mesa). */
    call<K extends CommandName>(name: K, ...args: CallArgs<K>): Promise<Result<DataOf<K>>> {
      const spec = COMMANDS[name] as Spec<unknown, unknown>;
      const argv = spec.argv(args[0]);
      const stdin = spec.stdin?.(args[0]);
      // --json first: global flags may precede the command, and never follow a `--`.
      const sent =
        stdin === undefined ? bridge(['--json', ...argv]) : bridge(['--json', ...argv], stdin);
      return sent as Promise<Result<DataOf<K>>>;
    },
  };
}

export type Client = ReturnType<typeof createClient>;
