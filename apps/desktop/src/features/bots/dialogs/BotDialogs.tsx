import type { ProjectRow } from '@mesa/core';
import { NewChatDialog } from '../chats/NewChatDialog';
import { GroupDialog } from '../groups/GroupDialog';
import { RemoveGroupDialog } from '../groups/RemoveGroupDialog';
import { LikeBotDialog } from '../new/LikeBotDialog';
import { NewBotDialog } from '../new/NewBotDialog';
import { BotSettingsDialog } from '../panel/settings/BotSettingsDialog';
import { PauseBotDialog } from '../pause/PauseBotDialog';
import { PauseSeveralDialog } from '../pause/PauseSeveralDialog';
import { ExportBotDialog } from '../share/ExportBotDialog';
import { ImportBotDialog } from '../share/ImportBotDialog';
import { ProposeBotDialog } from '../share/ProposeBotDialog';
import { TeamDialog } from '../team/TeamDialog';
import { useBotsContext } from '../useBots';
import { FreshBotDialog } from './FreshBotDialog';
import { RemoveBotDialog } from './RemoveBotDialog';
import { RenameBotDialog } from './RenameBotDialog';

/** The open bot dialog, wherever it was asked for (`openDialog`). */
export function BotDialogs(props: {
  projects: readonly ProjectRow[] | undefined;
  /** The project in view. */
  project?: string;
  /** The session in view: with one of a bot, a new bot starts on that bot's project. */
  session?: string;
}) {
  const bots = useBotsContext();
  const open = bots?.dialog;
  if (!open) return null;
  const project = bots.ofSession(props.session)?.project ?? props.project;
  if (open.kind === 'new')
    return (
      <NewBotDialog
        bots={bots}
        projects={props.projects}
        template={open.template}
        project={open.project ?? project}
      />
    );
  if (open.kind === 'import') return <ImportBotDialog bots={bots} projects={props.projects} />;
  if (open.kind === 'pause-several') return <PauseSeveralDialog bots={bots} />;
  if (open.kind === 'group') return <GroupDialog bots={bots} />;
  if (open.kind === 'group-remove') return <RemoveGroupDialog bots={bots} id={open.id} />;
  if (open.kind === 'team')
    return <TeamDialog bots={bots} projects={props.projects} project={open.project ?? project} />;
  if (open.kind === 'settings') {
    const bot = bots.bots?.find(({ id }) => id === open.id);
    return bot ? <BotSettingsDialog bots={bots} bot={bot} page={open.page} /> : null;
  }
  const bot = bots.named(open.name);
  if (!bot) return null;
  if (open.kind === 'remove') return <RemoveBotDialog bots={bots} bot={bot} />;
  if (open.kind === 'pause') return <PauseBotDialog bots={bots} bot={bot} />;
  if (open.kind === 'fresh') return <FreshBotDialog bots={bots} bot={bot} />;
  if (open.kind === 'chat') return <NewChatDialog bots={bots} bot={bot} />;
  if (open.kind === 'export') return <ExportBotDialog bots={bots} bot={bot} />;
  if (open.kind === 'propose') return <ProposeBotDialog bots={bots} bot={bot} />;
  if (open.kind === 'like')
    return <LikeBotDialog bots={bots} bot={bot} projects={props.projects} />;
  return <RenameBotDialog bots={bots} bot={bot} />;
}
