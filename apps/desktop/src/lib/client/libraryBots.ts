import type {
  BotDetail,
  BotImprovements,
  BotProposalLook,
  CompanyBotLook,
  CompanyBots,
} from '@mesa/core';
import { command, commandWith, type Recorded } from './spec';

type Install = { item: string; name?: string; project?: string };
type Proposal = { bot: string; parts: readonly string[]; lessons: string };

/** The bots of the profile's Company library (CONTEXT.md). */
export const libraryBotCommands = {
  'library.bots': command<CompanyBots>('library', 'bots'),
  /** The whole file of one, as it would be installed under `name`. */
  'library.bot': commandWith<Install, CompanyBotLook>((args) => ['library', 'bot', ...here(args)]),
  /** `seen` is the id of the text the person read. */
  'library.install': commandWith<
    Install & { seen: string },
    Recorded<BotDetail & { skipped: string[] }>
  >(({ seen, ...args }) => ['library', 'install', `--seen=${seen}`, ...here(args)]),
  'library.improvements': commandWith<{ bot: string }, BotImprovements[]>(({ bot }) => [
    'library',
    'improvements',
    '--',
    bot,
  ]),
  /** `on` says whether the rule it put in runs. */
  'library.accept': commandWith<
    { bot: string; change: string },
    { bot: string; part: string; on: boolean | null }
  >(({ bot, change }) => ['library', 'accept', '--', bot, change]),
  /** Without `change`, all that waits for no answer was seen. */
  'library.leaveOut': commandWith<{ bot: string; change?: string }, unknown>(({ bot, change }) => [
    'library',
    'leave-out',
    '--',
    bot,
    ...(change ? [change] : []),
  ]),
  /** What would leave this Mac, with nothing sent. */
  'library.proposeBotCheck': commandWith<Proposal, BotProposalLook>((args) => [
    ...proposing(args),
    '--check',
    '--',
    args.bot,
  ]),
  'library.proposeBot': commandWith<
    Proposal & { seen: string; title: string; why: string },
    { number: number; url: string }
  >(({ seen, title, why, ...args }) => [
    ...proposing(args),
    `--seen=${seen}`,
    ...(title ? [`--title=${title}`] : []),
    `--why=${why}`,
    '--',
    args.bot,
  ]),
};

const here = ({ item, name, project }: Install) => [
  ...(name ? [`--name=${name}`] : []),
  ...(project ? [`--project=${project}`] : []),
  '--',
  item,
];
const proposing = ({ parts, lessons }: Proposal) => [
  'library',
  'propose-bot',
  ...(parts.length ? [`--parts=${parts.join(',')}`] : []),
  ...(lessons ? [`--lessons=${lessons}`] : []),
];
