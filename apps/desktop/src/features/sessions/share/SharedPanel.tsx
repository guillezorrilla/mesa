import { Muted } from '@/components/text/Muted';
import { useOptional } from '@/lib/calls/useCommand';
import { ChatReading, useChatReading } from '../chat/reading/reading';
import { PanelBody } from '../pane/PanelBody';
import { SharedConversationView } from './SharedConversationView';

/** The shared conversation beside the terminal of the session that goes on from it, to read. */
export function SharedPanel(props: { sessionId: string; onOpenDiff?: () => void }) {
  const reading = useChatReading();
  const { data, error } = useOptional('share.show', { session: props.sessionId });
  return (
    <PanelBody
      label="Shared conversation"
      className="overflow-y-auto px-4 py-4 [container-type:inline-size]"
    >
      {data ? (
        <ChatReading value={reading}>
          <SharedConversationView shared={data} onOpenDiff={props.onOpenDiff} />
        </ChatReading>
      ) : (
        <Muted role="status" className="text-center">
          {error
            ? `The shared conversation did not open: ${error.message}`
            : 'Opening the shared conversation'}
        </Muted>
      )}
    </PanelBody>
  );
}
