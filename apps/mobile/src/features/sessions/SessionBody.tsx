import Search from 'lucide-react-native/icons/search';
import SquareTerminal from 'lucide-react-native/icons/square-terminal';
import { use, useState } from 'react';
import { Keyboard, View } from 'react-native';
import { ErrorNote } from '@/components/ErrorNote';
import { RoundButton } from '@/components/RoundButton';
import { Screen } from '@/components/Screen';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { useNow } from '@/lib/useNow';
import type { Outgoing } from '../compose/useSend';
import { CrewBar } from '../crew/CrewBar';
import { UpdatedLine } from '../mac/kept/UpdatedLine';
import { liveOf } from '../steps/liveOf';
import { OutputPane } from '../terminal/OutputPane';
import { ChatBottom } from './ChatBottom';
import { ChatList } from './ChatList';
import { ChatTop } from './ChatTop';
import { chatItems } from './chatItems';
import { SessionBar } from './SessionBar';
import { SessionHeader } from './SessionHeader';
import { SessionMenu } from './SessionMenu';
import type { SessionDetail } from './useSessionDetail';

/**
 * What a session said and is doing, as a conversation read bottom up: its state, links and
 * goal at the top, the replies and the person's messages (`echoes`, this screen's sends) in time
 * order, then what it is doing now, what waits on its turn and its pending prompt by the reply
 * bar. A coordinator's crew is a line under its bar, which opens in place. Its bar holds its menu
 * and a button that shows its output in place of the conversation, as orca's terminal tab.
 */
export function SessionBody({ session, echoes }: { session: SessionDetail; echoes: Outgoing[] }) {
  const { detail, error, keptAt, row: fallback } = use(session.read);
  const [panel, setPanel] = useState<'output' | 'find' | 'turns'>();
  const output = panel === 'output';
  const finding = panel === 'find';
  const now = useNow();

  const search = (
    <RoundButton
      icon={Search}
      label={finding ? 'Close search' : 'Find in chat'}
      selected={finding}
      onPress={() => setPanel(finding ? undefined : 'find')}
    />
  );
  if (!detail && fallback && !fallback.terminal) {
    // Macs that identify agents also support searching without reading the output log.
    return (
      <>
        <SessionBar row={fallback} readFailed leading={fallback.agent ? search : undefined} />
        <ChatList
          id={fallback.id}
          agent={fallback.agent}
          items={chatItems([], echoes)}
          finding={finding}
          chatSearch={!!fallback.agent}
          now={now}
          onTop={() => {}}
          top={
            <View className="gap-4 p-4">
              <SessionHeader row={fallback} now={now} />
              <Text variant="muted">{error}</Text>
              <Button variant="secondary" onPress={session.again}>
                <Text>Retry chat</Text>
              </Button>
            </View>
          }
          bottom={<View className="h-3" />}
        />
      </>
    );
  }
  if (!detail)
    return (
      <>
        <SessionBar readFailed={!!error} />
        <Screen>{error ? <ErrorNote text={error} /> : null}</Screen>
      </>
    );
  // While it works, the step it is on shows as the live line at the bottom, not yet as a row.
  const live = liveOf(detail);
  return (
    <>
      <SessionBar
        row={detail.row}
        onTurns={
          output
            ? undefined
            : () => {
                Keyboard.dismiss();
                setPanel('turns');
              }
        }
        readFailed={!!error}
        leading={search}
      >
        <RoundButton
          icon={SquareTerminal}
          label="Output"
          selected={output}
          onPress={() => setPanel(output ? undefined : 'output')}
        />
        <SessionMenu row={detail.row} archived={detail.archived} onDone={session.again} />
      </SessionBar>
      <CrewBar id={detail.row.id} />
      {error ? (
        <ErrorNote text={error} />
      ) : (
        <UpdatedLine at={keptAt} className="px-4 py-1 text-center" />
      )}
      {output ? (
        <OutputPane id={detail.row.id} />
      ) : (
        <ChatList
          id={detail.row.id}
          agent={detail.row.agent}
          finding={finding}
          closeTurns={panel === 'turns' ? () => setPanel(undefined) : undefined}
          chatSearch={detail.chatSearch}
          older={
            detail.more && !session.atMost && !session.loadingOlder ? session.older : undefined
          }
          items={chatItems(
            detail.replies,
            echoes,
            detail.steps?.filter((step) => step !== live?.step),
          )}
          now={now}
          top={
            <ChatTop
              detail={detail}
              now={now}
              loading={session.loadingOlder}
              atMost={session.atMost}
            />
          }
          bottom={<ChatBottom detail={detail} live={live} onChange={session.again} />}
          onTop={() => detail.more && session.older()}
        />
      )}
    </>
  );
}
