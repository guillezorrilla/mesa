import type { SessionChat, TreeRow } from '@mesa/core';
import { sessionFolder, takesImage } from '@mesa/core/browser';
import { type ComponentProps, type RefObject, use } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { MessageContext } from '../actions/useMessageActions';
import { SessionControlsPanel } from '../controls/SessionControlsPanel';
import { useChatGoal } from '../tools/useChatGoal';
import { ChatComposer } from './ChatComposer';
import { ComposerFooter } from './ComposerFooter';
import { QueueStack } from './QueueStack';
import { useInterrupt } from './useInterrupt';

export type SessionInput = Pick<
  ComponentProps<typeof ChatComposer>,
  | 'sessionId'
  | 'acting'
  | 'onSend'
  | 'image'
  | 'onPickImage'
  | 'onClearImage'
  | 'onGoals'
  | 'fillRef'
> & {
  row?: TreeRow;
  workspace?: ComponentProps<typeof ComposerFooter>['workspace'];
};

/** Connect the composer and its queue to the selected agent's controls and capabilities. */
export function SessionComposer(
  props: SessionInput & {
    chat?: SessionChat;
    fieldRef: RefObject<HTMLTextAreaElement | null>;
    blocked: boolean;
    showQueue: boolean;
  },
) {
  const { chat, blocked, row } = props;
  const actions = use(MessageContext);
  const goal = useChatGoal(
    props.sessionId,
    actions?.key,
    Boolean(
      chat?.delivery &&
        row?.managed &&
        !row.endedAt &&
        row.lastState.state === 'idle' &&
        !props.acting &&
        !blocked &&
        !chat.queue?.length,
    ),
  );
  const interrupt = useInterrupt(row);
  const composer: ComponentProps<typeof ChatComposer> = {
    sessionId: props.sessionId,
    commandScope: JSON.stringify([
      chat?.profile,
      row?.agent,
      row?.agentSessionId,
      row?.alive,
      row?.project,
      row?.managed && sessionFolder(row),
    ]),
    goal: chat?.delivery && actions?.live ? goal : undefined,
    fieldRef: props.fieldRef,
    fillRef: props.fillRef,
    chat,
    acting: props.acting,
    answerAbove: blocked,
    suggestion: chat?.suggestion,
    bot: row?.managed && (row.home || row.botChat) ? row.bot : undefined,
    files: row?.project
      ? { project: row.project, checkout: row.managed ? sessionFolder(row) : undefined }
      : undefined,
    image: props.image,
    onPickImage: row && takesImage(row) ? props.onPickImage : undefined,
    onClearImage: props.onClearImage,
    midTurnNote:
      row?.managed && row.agent === 'antigravity'
        ? 'Antigravity takes a message sent now once this turn ends.'
        : undefined,
    onSend: props.onSend,
    onGoals: props.onGoals,
    stop: { ...interrupt, onStop: interrupt.stop },
  };
  return (
    <>
      {goal.error && <ErrorLine>{goal.error}</ErrorLine>}
      {props.showQueue && chat ? (
        <QueueStack
          session={props.sessionId}
          chat={chat}
          working={interrupt.working}
          blocked={blocked}
        />
      ) : null}
      {row?.managed && row.view === 'structured' ? (
        <SessionControlsPanel row={row} composer={composer} workspace={props.workspace} />
      ) : (
        <>
          <ChatComposer {...composer} />
          <ComposerFooter workspace={props.workspace} />
        </>
      )}
    </>
  );
}
