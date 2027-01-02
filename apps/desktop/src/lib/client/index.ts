import type { Result } from '@mesa/core';
import { answerWithin } from '../calls/answerWithin';
import { oneAtATime } from '../calls/oneAtATime';
import { automationsCommands } from './bots/automations';
import { botAppsCommands } from './bots/botApps';
import { botLookCommands } from './bots/botLook';
import { botMemoryCommands } from './bots/botMemory';
import { botsCommands } from './bots/bots';
import { botWorkCommands } from './bots/botWork';
import { botChatsCommands } from './bots/chats';
import { botGroupCommands } from './bots/groups';
import { slackCommands } from './bots/slack';
import { botTeamCommands } from './bots/team';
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
import { apiCommands } from './profile/api';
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
import { requestLinkCommands } from './sessions/requestLink';
import { reviewCommands } from './sessions/review';
import { sessionsCommands } from './sessions/sessions';
import { shareCommands } from './sessions/share';
import { slashCommandsCommands } from './sessions/slash';
import { tasksCommands } from './sessions/tasks';
import { terminalCommands } from './sessions/terminal';
import { importsCommands } from './sources/imports';
import { sourcesCommands } from './sources/sources';
import { ticketsCommands } from './sources/tickets';
import type { Spec } from './spec';

/**
 * Sends one mesa argv, with `stdin` on its stdin when given (a secret, never argv), and resolves
 * with the envelope it printed; one that still runs after `limitMs` is stopped. The seam between the
 * renderer and the CLI.
 */
export type Bridge = (args: string[], stdin?: string, limitMs?: number) => Promise<unknown>;

/**
 * How long a look may take before it is given up and stopped: past what any read needs on a busy
 * Mac, so one that hangs holds back the next for this long and no longer.
 */
export const LOOK_LIMIT_MS = 120_000;
/**
 * How much later its process is stopped: a look at the sessions also ends and starts what is due,
 * and a new worktree's setup script alone may take two minutes.
 */
const STOP_AFTER_MS = 180_000;

/** Every command the app runs: its mesa argv and the type of its data. The client adds --json. */
const COMMANDS = {
  ...aboutCommands,
  ...apiCommands,
  ...auditCommands,
  ...movesCommands,
  ...automationsCommands,
  ...botsCommands,
  ...botChatsCommands,
  ...botGroupCommands,
  ...botTeamCommands,
  ...botLookCommands,
  ...botAppsCommands,
  ...botMemoryCommands,
  ...botWorkCommands,
  ...companyCommands,
  ...decisionsCommands,
  ...requestLinkCommands,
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
  ...terminalCommands,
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
  // shortcut: one entry per command and arguments looked at, as useCommand's replies; an LRU if that ever grows large.
  const looks = new Map<string, () => Promise<Result<unknown>>>();
  const asked = (name: CommandName, args: unknown) => {
    const spec = COMMANDS[name] as Spec<unknown, unknown>;
    const argv = spec.argv(args);
    const stdin = spec.stdin?.(args);
    return { spec, argv, stdin, key: JSON.stringify([argv, stdin]) };
  };
  return {
    /**
     * `call` for a read that is polled or asked again at an event: of one command with the same
     * arguments one look runs and one more waits, shared by all who ask meanwhile (oneAtATime), and
     * one that does not answer in time is a failure, so the next one runs, and is stopped later.
     */
    look<K extends CommandName>(name: K, ...args: CallArgs<K>): Promise<Result<DataOf<K>>> {
      const { spec, argv, stdin, key } = asked(name, args[0]);
      let look = looks.get(key);
      if (!look) {
        const limitMs = spec.limitMs ?? LOOK_LIMIT_MS;
        const flags = argv.findIndex((word) => word.startsWith('-'));
        const what = ['mesa', ...argv.slice(0, flags < 0 ? undefined : flags)].join(' ');
        look = oneAtATime(() =>
          answerWithin(
            bridge(['--json', ...argv], stdin, limitMs + STOP_AFTER_MS) as Promise<Result<unknown>>,
            limitMs,
            what,
          ),
        );
        looks.set(key, look);
      }
      return look() as Promise<Result<DataOf<K>>>;
    },
    /** For a look the person gave up: the next one of the same command does not wait for it. */
    forgetLook<K extends CommandName>(name: K, ...args: CallArgs<K>): void {
      looks.delete(asked(name, args[0]).key);
    },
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
