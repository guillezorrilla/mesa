import type { Agent, GuardrailCheck, ManagedRow, SessionImage, TreeRow } from '@mesa/core';
import { sessionTitle } from '@mesa/core/browser';
import { SendToBotDialog } from '@/features/bots/send/SendToBotDialog';
import { useBotsContext } from '@/features/bots/useBots';
import type { Company } from '@/features/organization/company';
import type { ChatSubmission } from '../selected/prompt/useSessionPrompt';
import { ShareDialog } from '../share/ShareDialog';
import type { SessionCommands } from '../useSessionCommands';
import { ArchiveDialog } from './ending/ArchiveDialog';
import { DescendantDialog } from './ending/DescendantDialog';
import { RemoveDialog } from './ending/RemoveDialog';
import { GuardrailDialog } from './GuardrailDialog';
import { LogDialog } from './LogDialog';
import { RenameDialog } from './RenameDialog';
import { DependencyDialog } from './starting/DependencyDialog';
import { ForkDialog } from './starting/ForkDialog';
import { HandoffDialog } from './starting/HandoffDialog';
import { TerminalModelDialog } from './starting/TerminalModelDialog';
import { WorkerDialog } from './starting/WorkerDialog';

/**
 * The one dialog open in Sessions, if any: a row's Rename, Hand off, Log, or
 * Remove, or the guardrail's ask on a prompt a row's Send sent (its form is cleared once sent).
 */
export type OpenDialog =
  | {
      kind:
        | 'terminal-model'
        | 'rename'
        | 'log'
        | 'remove'
        | 'fork'
        | 'dependency'
        | 'share'
        | 'stop-descendants'
        | 'remove-descendants'
        | 'worker'
        | 'bot';
      row: ManagedRow;
    }
  /** Archive one session, or several confirmed together. */
  | { kind: 'archive'; rows: ManagedRow[] }
  /** Hand off, to `agent` when a swap asked for it. */
  | { kind: 'handoff'; row: ManagedRow; agent?: Agent }
  | {
      kind: 'guardrail';
      id: string;
      prompt: string;
      form: HTMLFormElement;
      check: GuardrailCheck;
      image?: SessionImage;
      submission?: ChatSubmission;
    };

/** Renders Sessions' open dialog, whose confirm runs its command. */
export function SessionDialogs({
  dialog,
  rows,
  selectedSession,
  acting,
  commands,
  sharingOff,
  company,
  onShared,
  onSend,
  onClose,
}: {
  dialog?: OpenDialog;
  rows: TreeRow[];
  selectedSession?: string;
  acting: boolean;
  commands: SessionCommands;
  /** Why a session may not be shared, if it may not. */
  sharingOff: (row: TreeRow) => string | undefined;
  company?: Company;
  /** After a share is made, updated or removed. */
  onShared: () => void;
  /** Sends the guardrail's prompt again, past its ask. */
  onSend: (
    id: string,
    prompt: string,
    form: HTMLFormElement,
    yes: boolean,
    image?: SessionImage,
    submission?: ChatSubmission,
  ) => void;
  onClose: () => void;
}) {
  const bots = useBotsContext();
  return (
    <>
      {dialog?.kind === 'bot' && bots && (
        <SendToBotDialog
          bots={bots}
          given={{
            task: `session:${dialog.row.id}`,
            called: sessionTitle(dialog.row),
            work: true,
          }}
          onClose={onClose}
        />
      )}
      {dialog?.kind === 'terminal-model' && dialog.row.agent !== 'terminal' && (
        <TerminalModelDialog
          agent={dialog.row.agent}
          disabled={acting}
          onRestart={(model) => commands.restartModel(dialog.row, model)}
          onCancel={onClose}
        />
      )}
      {dialog?.kind === 'worker' && (
        <WorkerDialog
          parentAgent={dialog.row.agent}
          sessionId={dialog.row.id}
          project={dialog.row.project}
          bot={dialog.row.bot}
          disabled={acting}
          onStart={(task, how) => commands.startWorker(dialog.row, task, how)}
          onCancel={onClose}
        />
      )}
      {dialog?.kind === 'handoff' && (
        <HandoffDialog
          row={dialog.row}
          agent={dialog.agent}
          disabled={acting}
          onHandoff={(note, keep, agent) => commands.handoff(dialog.row.id, note, keep, agent)}
          onCancel={onClose}
        />
      )}
      {dialog?.kind === 'fork' && (
        <ForkDialog
          row={dialog.row}
          disabled={acting}
          onFork={(branch) => commands.fork(dialog.row.id, branch)}
          onCancel={onClose}
        />
      )}
      {dialog?.kind === 'dependency' && (
        <DependencyDialog
          row={dialog.row}
          rows={rows}
          disabled={acting}
          onSave={(change) => commands.saveDependency(dialog.row.id, change)}
          onCancel={onClose}
        />
      )}
      {dialog?.kind === 'share' && (
        <ShareDialog
          row={dialog.row}
          off={sharingOff(dialog.row as TreeRow)}
          company={company}
          onChanged={onShared}
          onClose={onClose}
        />
      )}
      {dialog?.kind === 'log' && <LogDialog row={dialog.row} onClose={onClose} />}
      {dialog?.kind === 'rename' && (
        <RenameDialog
          sessionId={dialog.row.id}
          name={dialog.row.name}
          disabled={acting}
          onRename={(name) => commands.rename(dialog.row.id, name)}
          onCancel={onClose}
        />
      )}
      {dialog?.kind === 'guardrail' && (
        <GuardrailDialog
          action="send"
          about={`this prompt goes to ${dialog.id}`}
          check={dialog.check}
          disabled={acting}
          onConfirm={() =>
            dialog.image && selectedSession !== dialog.id
              ? onClose()
              : onSend(dialog.id, dialog.prompt, dialog.form, true, dialog.image, dialog.submission)
          }
          onCancel={onClose}
        />
      )}
      {dialog?.kind === 'remove' && (
        <RemoveDialog
          row={dialog.row}
          disabled={acting}
          onRemove={(opts) => commands.remove(dialog.row.id, opts)}
          onCancel={onClose}
        />
      )}
      {(dialog?.kind === 'stop-descendants' || dialog?.kind === 'remove-descendants') && (
        <DescendantDialog
          row={dialog.row}
          action={dialog.kind === 'stop-descendants' ? 'stop' : 'remove'}
          disabled={acting}
          onConfirm={(ids, options) =>
            commands.cascade(
              dialog.kind === 'stop-descendants' ? 'stop' : 'remove',
              dialog.row.id,
              ids,
              options,
            )
          }
          onCancel={onClose}
        />
      )}
      {dialog?.kind === 'archive' && (
        <ArchiveDialog
          rows={dialog.rows}
          disabled={acting}
          onArchive={() => commands.archive(dialog.rows.map((row) => row.id))}
          onDelete={(id) => commands.deletePermanently(id)}
          onCancel={onClose}
        />
      )}
    </>
  );
}
