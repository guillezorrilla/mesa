import type { Config, SessionImage, TreeRow } from '@mesa/core';
import { exited, sessionFolder, takesImage } from '@mesa/core/browser';
import { ArrowDown } from 'lucide-react';
import { type ComponentProps, type ReactNode, type Ref, use, useRef, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { RunTab } from '@/features/bots/activity/useChatTabs';
import { cn } from '@/lib/utils';
import { PendingPromptCard } from '../answer/PendingPromptCard';
import { awaitsAnswer, PromptCard } from '../answer/PromptCard';
import type { CrewActions } from '../crew/CrewPanel';
import type { SendChat, SentPrompt } from '../selected/prompt/useSessionPrompt';
import { MessageTools } from './actions/MessageTools';
import { MessageContext, type OnForked, useMessageActions } from './actions/useMessageActions';
import { AdvisorWait } from './composer/AdvisorWait';
import { ChatComposer, type FillComposer } from './composer/ChatComposer';
import { QueueStack } from './composer/QueueStack';
import { useInterrupt } from './composer/useInterrupt';
import { SessionControlsPanel } from './controls/SessionControlsPanel';
import { CrewChat } from './crew/CrewChat';
import { CrewStrip } from './crew/CrewStrip';
import { ChatMessages } from './messages/ChatMessages';
import { PendingMessages } from './messages/PendingMessages';
import { SharedPart } from './messages/SharedPart';
import { useCopyCode } from './messages/useCopyCode';
import { ChatNavigation } from './navigation/ChatNavigation';
import { useTranscript } from './navigation/useTranscript';
import { ChatReading, useChatReading } from './reading/reading';
import { type ChatRead, useChat } from './useChat';
import { useFollowedChat } from './useFollowedChat';
import { PlanProgress } from './work/PlanProgress';

/**
 * The one column every part of the chat shares, messages to composer: the pane's width with even
 * gutters, up to a width a reply still reads at.
 */
const COLUMN = 'mx-auto w-full min-w-0 px-6';

type ChatPanelProps = {
  sessionId: string;
  /** The session's row, for the prompt it waits on. */
  row?: TreeRow;
  acting: boolean;
  sent?: SentPrompt;
  /** Why the last prompt was not sent: a guardrail's block, or the send's failure. */
  refused?: string;
  onSend: SendChat;
  onForked?: OnForked;
  /** The image picked to send with the next prompt, and picking or dropping it. */
  image?: SessionImage;
  onPickImage?: () => void;
  onClearImage?: () => void;
  /** Opens the session's diff, for an Edited card's See all; none when it has no diff. */
  onOpenDiff?: () => void;
  onGoals?: () => void;
  workspace?: ComponentProps<typeof SessionControlsPanel>['workspace'];
  /** The profile's terminal settings, whose colours a command's output draws in. */
  terminal?: Config['terminal'];
  /** The Crew panel's actions, for a coordinator's worker cards and crew strip, and its children's states (crewStamp). */
  crew?: CrewActions;
  crewStamp?: string;
  /** The run of a rule to show alone, of a bot's Home chat. */
  run?: RunTab;
  /** Shows the session's terminal, for a prompt only it can answer. */
  onTerminal?: () => void;
  /** Puts a prompt in its composer, for a panel beside it that suggests one. */
  fillRef?: Ref<FillComposer>;
};

/** Whether a session's chat comes from its host's live stream: a Structured one (ADR-0029). */
const followedRow = (row?: TreeRow) => Boolean(row?.managed && row.view === 'structured');

/**
 * The selected session as a chat: the person's prompts and its agent's replies, oldest at the
 * top, and a composer that sends to the same session. A Structured session's chat comes from its
 * host's live stream (a reply grows as it is written); another's from its transcript. It opens at
 * the bottom and follows new replies while there; scrolled up, it holds still and offers New; at
 * the top it reads further back. A slash command shows with its output. A turn that changed files
 * closes with their card. A prompt sent shows at once (Sending, or Queued mid-turn; a command as
 * Running) until the chat holds it. A Structured session's pending prompt comes on the same
 * stream. A view switch swaps the source, as the two are separate components.
 */
export function ChatPanel(props: ChatPanelProps) {
  const reading = useChatReading();

  const chat = (
    <ChatReading value={reading}>
      {followedRow(props.row) ? (
        <FollowedChat key={props.sessionId} {...props} />
      ) : (
        <TranscriptChat key={props.sessionId} {...props} />
      )}
    </ChatReading>
  );
  // A coordinator's chat reads its crew once, for its cards and strip.
  return props.crew && props.row?.managed && props.row.children.length ? (
    <CrewChat sessionId={props.sessionId} stamp={props.crewStamp ?? ''} actions={props.crew}>
      {chat}
    </CrewChat>
  ) : (
    chat
  );
}

function FollowedChat(props: ChatPanelProps) {
  return (
    <ChatView {...props} read={{ ...useFollowedChat(props.sessionId, props.sent), cards: true }} />
  );
}

function TranscriptChat(props: ChatPanelProps) {
  return <ChatView {...props} read={useChat(props.sessionId, props.sent)} />;
}

function ChatView({ read, ...props }: ChatPanelProps & { read: ChatRead }) {
  const { error, sending, loadingOlder } = read;
  const { chat, transcript, scroll, navigation, announcement, reveal, divider } = useTranscript(
    props.sessionId,
    read,
    props.row?.lastState.state === 'working',
    props.run?.id,
  );
  const { scroller, atBottom, fresh, onScroll, toBottom, keepBottom, readOlder } = scroll;
  const { settings } = use(ChatReading);
  const column = cn(
    COLUMN,
    settings.width === 'compact'
      ? 'max-w-[53rem]'
      : settings.width === 'comfortable'
        ? 'max-w-[max(53rem,calc(84%+3rem))]'
        : undefined,
  );
  const copy = useCopyCode();
  const messages = chat?.messages ?? [];
  /** It goes on from a share, whose conversation comes before its own first message. */
  const shared = Boolean(props.row?.managed && props.row.shareFiles) && !props.run;
  const composer = useRef<HTMLTextAreaElement>(null);
  const interrupt = useInterrupt(props.row);
  const focusComposer = () => composer.current?.focus();
  /** The footer's model menu, which `/model` opens in a Structured chat. */
  const [modelOpen, setModelOpen] = useState(false);
  const actions = useMessageActions(
    props.sessionId,
    { ...read, chat },
    scroller,
    props.row,
    props.onForked,
  );
  const blocked = read.prompt === undefined ? awaitsAnswer(props.row) : Boolean(read.prompt);
  const compose = (tools?: ReactNode) => (
    <ChatComposer
      tools={tools}
      onGoals={props.onGoals}
      chat={chat}
      fieldRef={composer}
      fillRef={props.fillRef}
      sessionId={props.sessionId}
      bot={props.row?.managed && props.row.home ? props.row.bot : undefined}
      acting={props.acting}
      answerAbove={blocked}
      suggestion={chat?.suggestion}
      files={
        props.row?.project
          ? {
              project: props.row.project,
              checkout: props.row.managed ? sessionFolder(props.row) : undefined,
            }
          : undefined
      }
      image={props.image}
      onPickImage={props.row && takesImage(props.row) ? props.onPickImage : undefined}
      midTurnNote={
        props.row?.managed && props.row.agent === 'antigravity'
          ? 'Antigravity takes a message sent now once this turn ends.'
          : undefined
      }
      onClearImage={props.onClearImage}
      onSend={props.onSend}
      stop={{ ...interrupt, onStop: () => void interrupt.stop() }}
      onCommand={
        read.cards
          ? (prompt) => {
              // As in Claude Desktop: /model picks from the footer's menu, nothing is sent.
              if (prompt.trim() !== '/model') return false;
              setModelOpen(true);
              return true;
            }
          : undefined
      }
    />
  );
  const panel = (
    <section
      data-chat-panel
      style={{ '--chat-size': `${settings.size}px` } as React.CSSProperties}
      aria-label={`Session ${props.sessionId} chat`}
      className="relative flex h-full min-w-0 flex-1 flex-col"
    >
      <div role="status" aria-live="polite" aria-atomic="true" className="sr-only">
        {announcement && <span key={announcement.id}>{announcement.text}</span>}
      </div>
      <div className="relative flex flex-1 flex-col min-h-0">
        <ChatNavigation {...navigation} />
        <section
          ref={scroller}
          data-scroller
          data-stats={settings.stats}
          aria-label="Chat messages"
          // biome-ignore lint/a11y/noNoninteractiveTabindex: keyboard readers scroll the transcript with Page Up and Down.
          tabIndex={0}
          data-testid="chat-messages"
          className="min-h-0 flex-1 overflow-y-auto [container-type:inline-size] [overflow-anchor:none] data-[stats=false]:[&_[data-turn-stats]]:hidden [scrollbar-color:var(--border)_transparent] [scrollbar-width:thin]"
          onScroll={onScroll}
        >
          <div className={cn(column, 'pt-6 pb-3')}>
            <ol className="flex flex-col gap-6 empty:hidden pb-6">
              {chat?.more && !props.run && (
                <li className="self-center">
                  <Button variant="ghost" size="sm" disabled={loadingOlder} onClick={readOlder}>
                    {loadingOlder ? 'Reading older messages' : 'Older messages'}
                  </Button>
                </li>
              )}
              {shared && chat && !chat.more && (
                <SharedPart
                  sessionId={props.sessionId}
                  terminal={props.terminal}
                  onOpenDiff={props.onOpenDiff}
                  onDrawn={keepBottom}
                />
              )}
            </ol>
            <ChatMessages
              sessionId={props.sessionId}
              chat={chat}
              transcript={transcript}
              reveal={reveal}
              scroll={scroll}
              divider={settings.divider ? divider : undefined}
              run={props.run}
              terminal={props.terminal}
              onCopyCode={copy}
              onOpenDiff={props.onOpenDiff}
              onFocusComposer={focusComposer}
            />
            <ol className="flex flex-col gap-6 empty:hidden">
              {!props.run && (
                <PendingMessages
                  sessionId={props.sessionId}
                  row={props.row}
                  sent={props.sent}
                  sending={sending}
                />
              )}
            </ol>
          </div>
          {chat && !shared && !messages.length && !sending && !chat.activity?.length && (
            <Muted className="p-6 text-center">
              {/* An agent that runs writes its transcript with its first prompt: none is no fault. */}
              {props.row && !exited(props.row)
                ? 'No messages yet. Write the first one below.'
                : (chat.unavailable ?? 'No messages yet.')}
            </Muted>
          )}
          {error && !chat && <Muted className="p-6 text-center">{error.message}</Muted>}
        </section>
      </div>
      <div className={cn(column, 'relative grid grid-cols-1 gap-2 pb-2')}>
        {(!atBottom || fresh) && (
          <Button
            size="sm"
            variant="secondary"
            className="-translate-x-1/2 absolute bottom-full left-1/2 mb-3 rounded-full shadow-sm"
            aria-label={fresh ? 'New' : 'Jump to latest'}
            onClick={toBottom}
          >
            <ArrowDown aria-hidden /> {fresh && 'New'}
          </Button>
        )}
        {read.prompt === undefined ? (
          <PromptCard row={props.row} onTerminal={props.onTerminal} className={PROMPT} />
        ) : (
          read.prompt && (
            <PendingPromptCard
              key={read.prompt.status === 'pending' ? read.prompt.id : 'unsupported'}
              session={props.sessionId}
              prompt={read.prompt}
              onTerminal={props.onTerminal}
              className={PROMPT}
            />
          )
        )}
        {props.refused && <ErrorLine className="px-2 text-xs">{props.refused}</ErrorLine>}
        <AdvisorWait row={props.row} />
        <CrewStrip />
        {!props.run && <PlanProgress messages={messages} />}
        <MessageTools />
        {!props.run && chat ? (
          <QueueStack
            session={props.sessionId}
            chat={chat}
            working={interrupt.working}
            blocked={blocked}
          />
        ) : null}
        {props.row?.managed && props.row.view === 'structured' ? (
          <SessionControlsPanel
            row={props.row}
            items={messages.length}
            workspace={props.workspace}
            modelOpen={modelOpen}
            onModelOpenChange={setModelOpen}
            onReturnFocus={focusComposer}
          >
            {compose}
          </SessionControlsPanel>
        ) : (
          compose()
        )}
      </div>
    </section>
  );
  return <MessageContext value={actions}>{panel}</MessageContext>;
}

/** The prompt card's place above the composer. */
const PROMPT = 'mx-0 mt-0 shadow-sm';
