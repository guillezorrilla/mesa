import type { SessionChat, TreeRow } from '@mesa/core';
import { sessionFolder, takesImage } from '@mesa/core/browser';
import type { ComponentProps, RefObject } from 'react';
import { SessionControlsPanel } from '../controls/SessionControlsPanel';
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
  const interrupt = useInterrupt(row);
  const composer: ComponentProps<typeof ChatComposer> = {
    sessionId: props.sessionId,
    fieldRef: props.fieldRef,
    fillRef: props.fillRef,
    chat,
    acting: props.acting,
    answerAbove: blocked,
    suggestion: chat?.suggestion,
    bot: row?.managed && row.home ? row.bot : undefined,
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
