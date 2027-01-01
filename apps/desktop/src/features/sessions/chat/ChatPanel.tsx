import type { Config, TreeRow } from '@mesa/core';
import { exited } from '@mesa/core/browser';
import { ArrowDown } from 'lucide-react';
import { use, useRef } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { RunTab } from '@/features/bots/activity/useChatTabs';
import { cn } from '@/lib/utils';
import { PendingPromptCard } from '../answer/PendingPromptCard';
import { awaitsAnswer, PromptCard } from '../answer/PromptCard';
import type { CrewActions } from '../crew/CrewPanel';
import { GuardrailDialog } from '../dialogs/GuardrailDialog';
import type { SentPrompt } from '../selected/prompt/useSessionPrompt';
import { MessageTools } from './actions/MessageTools';
import { MessageContext, type OnForked, useMessageActions } from './actions/useMessageActions';
import { AdvisorWait } from './composer/AdvisorWait';
import { SessionComposer, type SessionInput } from './composer/SessionComposer';
import { CrewChat } from './crew/CrewChat';
import { CrewStrip } from './crew/CrewStrip';
import { ChatMessages } from './messages/ChatMessages';
import { PendingMessages } from './messages/PendingMessages';
import { SharedPart } from './messages/SharedPart';
import { useCopyCode } from './messages/useCopyCode';
import { ChatNavigation } from './navigation/ChatNavigation';
import { runMessages } from './navigation/history';
import { useTranscript } from './navigation/useTranscript';
import { ChatReading, useChatReading } from './reading/reading';
import { ChatToolsPanel } from './tools/ChatToolsPanel';
import { useChatTools, type WorkspaceTools } from './tools/useChatTools';
import { type ChatRead, useChat } from './useChat';
import { useFollowedChat } from './useFollowedChat';
import { HandsFreeBar } from './voice/HandsFreeBar';
import { useChatVoice, VoiceContext } from './voice/useChatVoice';
import { PlanProgress } from './work/PlanProgress';
import { TurnProgress } from './work/TurnProgress';

/**
 * The one column every part of the chat shares, messages to composer: the pane's width with even
 * gutters, up to a width a reply still reads at.
 */
const COLUMN = 'mx-auto w-full min-w-0 px-6';

type ChatPanelProps = SessionInput & {
  workspaceTools?: WorkspaceTools;
  sent?: SentPrompt;
  /** Why the last prompt was not sent: a guardrail's block, or the send's failure. */
  refused?: string;
  onForked?: OnForked;
  /** Opens the session's diff, for an Edited card's See all; none when it has no diff. */
  onOpenDiff?: () => void;
  /** The profile's terminal settings, whose colours a command's output draws in. */
  terminal?: Config['terminal'];
  /** The Crew panel's actions, for a coordinator's worker cards and crew strip, and its children's states (crewStamp). */
  crew?: CrewActions;
  crewStamp?: string;
  /** The run of a rule to show alone, of a bot's Home chat. */
  run?: RunTab;
  /** Shows the session's terminal, for a prompt only it can answer. */
  onTerminal?: () => void;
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
  return (
    <CrewChat
      sessionId={props.sessionId}
      stamp={props.crewStamp ?? ''}
      actions={props.row?.managed && props.row.children.length ? props.crew : undefined}
    >
      {chat}
    </CrewChat>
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
  const working = props.row?.lastState.state === 'working';
  const { chat, transcript, scroll, navigation, announcement, reveal, divider } = useTranscript(
    props.sessionId,
    read,
    working,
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
  const focusComposer = () => composer.current?.focus();
  const tools = useChatTools(
    props.sessionId,
    props.row?.agent === 'claude' || props.row?.agent === 'codex',
    props.workspaceTools,
    props.run?.id,
  );
  const actions = useMessageActions(
    props.sessionId,
    { ...read, chat },
    scroller,
    props.row,
    props.onForked,
    tools,
  );
  const blocked = read.prompt === undefined ? awaitsAnswer(props.row) : Boolean(read.prompt);
  const { row } = props;
  const voice = useChatVoice({
    sessionId: props.sessionId,
    available: Boolean(row?.managed && (row.home || row.botChat) && !row.endedAt && !props.run),
    chat: read.chat,
    working,
    sending: Boolean(sending),
    blocked,
    draftKey: actions.key,
    insert: actions.insert,
    field: composer,
  });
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
              {working && !blocked && !props.run && (
                <TurnProgress messages={messages} workingSince={props.row?.lastState.at} />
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
        <CrewStrip onOpen={props.workspaceTools?.crew} />
        {!props.run && <PlanProgress messages={messages} />}
        <MessageTools />
        <HandsFreeBar />
        <SessionComposer
          {...props}
          fieldRef={composer}
          chat={chat}
          blocked={blocked}
          showQueue={!props.run}
        />
      </div>
    </section>
  );
  return (
    <MessageContext value={actions}>
      <VoiceContext value={voice}>{panel}</VoiceContext>
      {tools.guard && <GuardrailDialog action="send" {...tools.guard} />}
      {props.workspaceTools?.host && (
        <ChatToolsPanel
          workspace={props.workspaceTools}
          host={props.workspaceTools.host}
          session={props.sessionId}
          messages={props.run ? runMessages(transcript.rows) : messages}
          row={props.row}
          onSeeAll={props.onOpenDiff}
        />
      )}
    </MessageContext>
  );
}

/** The prompt card's place above the composer. */
const PROMPT = 'mx-0 mt-0 shadow-sm';
