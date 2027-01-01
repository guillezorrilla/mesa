import type { ProjectRow } from '@mesa/core';
import { NewChatDialog } from './chats/NewChatDialog';
import { EditBotDialog } from './edit/EditBotDialog';
import { FreshBotDialog } from './FreshBotDialog';
import { NewBotDialog } from './new/NewBotDialog';
import { PauseBotDialog } from './pause/PauseBotDialog';
import { PauseSeveralDialog } from './pause/PauseSeveralDialog';
import { RemoveBotDialog } from './RemoveBotDialog';
import { ExportBotDialog } from './share/ExportBotDialog';
import { ImportBotDialog } from './share/ImportBotDialog';
import { ProposeBotDialog } from './share/ProposeBotDialog';
import { useBotsContext } from './useBots';

/** The open bot dialog, wherever it was asked for (`openDialog`). */
export function BotDialogs(props: {
  projects: readonly ProjectRow[] | undefined;
  /** The project in view. */
  project?: string;
}) {
  const bots = useBotsContext();
  const open = bots?.dialog;
  if (!open) return null;
  if (open.kind === 'new')
    return (
      <NewBotDialog
        bots={bots}
        projects={props.projects}
        template={open.template}
        project={open.project ?? props.project}
      />
    );
  if (open.kind === 'import') return <ImportBotDialog bots={bots} projects={props.projects} />;
  if (open.kind === 'pause-several') return <PauseSeveralDialog bots={bots} />;
  const bot = 'name' in open ? bots.named(open.name) : undefined;
  if (!bot) return null;
  if (open.kind === 'remove') return <RemoveBotDialog bots={bots} bot={bot} />;
  if (open.kind === 'pause') return <PauseBotDialog bots={bots} bot={bot} />;
  if (open.kind === 'fresh') return <FreshBotDialog bots={bots} bot={bot} />;
  if (open.kind === 'chat') return <NewChatDialog bots={bots} bot={bot} />;
  if (open.kind === 'export') return <ExportBotDialog bots={bots} bot={bot} />;
  if (open.kind === 'propose') return <ProposeBotDialog bots={bots} bot={bot} />;
  return <EditBotDialog bots={bots} projects={props.projects} name={bot.name} />;
}
