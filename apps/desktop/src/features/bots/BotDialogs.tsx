import type { ProjectRow } from '@mesa/core';
import { EditBotDialog } from './edit/EditBotDialog';
import { NewBotDialog } from './NewBotDialog';
import { RemoveBotDialog } from './RemoveBotDialog';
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
  if (open.kind === 'new') return <NewBotDialog bots={bots} {...props} />;
  const bot = bots.named(open.name);
  if (!bot) return null;
  if (open.kind === 'remove') return <RemoveBotDialog bots={bots} bot={bot} />;
  return <EditBotDialog bots={bots} projects={props.projects} name={bot.name} />;
}
