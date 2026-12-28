import type { SessionChat, SessionImage } from '@mesa/core';
import { botLabel } from '@mesa/core/browser';
import { ArrowUp, ChevronUp, Square, Target, X } from 'lucide-react';
import {
  type ReactNode,
  type Ref,
  type RefObject,
  use,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Kbd } from '@/components/text/Kbd';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { useBotsContext } from '@/features/bots/useBots';
import { MentionMenu } from '../../mention/MentionMenu';
import { mentioned } from '../../mention/mentions';
import { type MentionFiles, useMentionMenu } from '../../mention/useMentionMenu';
import type { SendChat } from '../../selected/prompt/useSessionPrompt';
import { SlashMenu } from '../../slash/SlashMenu';
import { useSlashMenu } from '../../slash/useSlashMenu';
import { ChatReading } from '../reading/reading';
import { ComposerTools } from '../tools/ComposerTools';
import type { useChatGoal } from '../tools/useChatGoal';
import { DraftButtons, DraftChips, SavedDraft } from './DraftChips';
import { midTurn, submitsPrompt } from './delivery';
import { useAttachments } from './useAttachments';
import { useDraft } from './useDraft';

/** Puts a prompt in the empty composer, with the keyboard; false when it holds a draft. */
export type FillComposer = (prompt: string) => boolean;

/**
 * Chat's composer, a card docked at the chat's foot: + attaches an image, Enter sends what is
 * typed into the session's terminal (the guarded send), Shift+Enter starts a new line, and the
 * field grows with its text up to a cap. While the agent works, an empty field's Send is Stop,
 * and Esc stops it too. The form clears once the prompt is typed.
 */
export function ChatComposer(props: {
  sessionId: string;
  commandScope?: string;
  tools?: ReactNode;
  goal?: ReturnType<typeof useChatGoal>;
  onGoals?: () => void;
  /** The bot whose chat this is, which the empty field names. */
  bot?: string;
  acting: boolean;
  /** The agent waits on a prompt's answer: typing would not reach it. */
  answerAbove?: boolean;
  /** The image picked to send with the prompt, attached only when picked for this session. */
  image?: SessionImage;
  onPickImage?: () => void;
  onClearImage?: () => void;
  /** What becomes of a message sent while the agent works, shown then. */
  midTurnNote?: string;
  chat?: SessionChat;
  onSend: SendChat;
  /** Takes a prompt the chat answers itself (`/model` opens its menu): true when it did, so nothing is sent. */
  onCommand?: (prompt: string) => boolean;
  /** Where the files `@` offers are. */
  files?: MentionFiles;
  /** The prompt the agent predicts comes next: dim in the empty field, Tab or Right takes it. */
  suggestion?: string;
  /** The field, for a card that gives the keys back when it closes. */
  fieldRef?: RefObject<HTMLTextAreaElement | null>;
  fillRef?: Ref<FillComposer>;
  /** Stop for an agent mid-turn: Send becomes Stop while the field is empty, and Esc stops it. */
  stop?: { working: boolean; stopping: boolean; onStop: () => void };
}) {
  const { settings } = use(ChatReading);
  const [caret, setCaret] = useState(0);
  const own = useRef<HTMLTextAreaElement>(null);
  const field = props.fieldRef ?? own;
  const state = useDraft(
    props.sessionId,
    field,
    props.chat,
    props.chat?.delivery
      ? () => {
          const form = field.current?.form;
          if (!form || props.answerAbove || props.acting || props.stop?.working) return;
          props.onSend('Continue', form, undefined, {
            action: 'send',
            mentionText: '',
            message: { text: 'Continue', id: crypto.randomUUID(), files: [] },
            accepted: () => {},
          });
        }
      : undefined,
  );
  const bots = useBotsContext();
  const asksOthers = mentioned(state.prompt, bots?.bots ?? []).some(
    (bot) => bot.name !== props.bot,
  );
  const legacy = useRef<ReturnType<typeof state.submit> | undefined>(undefined);
  const {
    draft: { text },
    setText,
  } = state;
  const delivery = props.chat?.delivery;
  const attachments = useAttachments(
    props.sessionId,
    delivery ? props.chat?.profile : undefined,
    state.attach,
  );
  const slash = useSlashMenu(props.sessionId, text, setText, props.commandScope);
  const mention = useMentionMenu(
    text,
    caret,
    (next, at) => {
      setText(next);
      setCaret(at);
    },
    field,
    props.files,
  );
  useImperativeHandle(props.fillRef, () => (prompt: string) => {
    if (state.occupied || props.answerAbove) return false;
    state.collapse(false);
    setText(prompt);
    field.current?.focus();
    return true;
  });
  // shortcut: a web view without field-sizing (Safari before 26.2) grows the field here instead.
  // biome-ignore lint/correctness/useExhaustiveDependencies: it measures the field each time its text changes.
  useLayoutEffect(() => {
    const view = field.current;
    if (!view || globalThis.CSS?.supports?.('field-sizing', 'content')) return;
    view.style.height = 'auto';
    view.style.height = `${view.scrollHeight}px`;
  }, [text]);
  const image = props.image?.session === props.sessionId ? props.image : undefined;
  const ghost = !text && !props.answerAbove ? props.suggestion : undefined;
  // With a draft, Send stays: it queues behind the turn, as in Claude Desktop and orca.
  const stopping = props.stop?.working && !state.occupied && !image ? props.stop : undefined;
  const busy =
    slash.blocked || state.loading || props.acting || props.answerAbove || attachments.pending;
  // Bot fan-out happens on a direct send, never from a later queue replay.
  const duringTurn =
    props.stop?.working && delivery && !text.trimStart().startsWith('/') && !asksOthers
      ? midTurn[delivery]
      : undefined;
  const submit = (form: HTMLFormElement, queue = false) => {
    if (busy || (!state.occupied && !image)) return;
    const prompt = state.text;
    if (!image && !state.draft.files.length && props.onCommand?.(prompt)) return state.clear();
    if (delivery && !image) {
      const action = queue ? 'queue' : (duringTurn?.action ?? 'send');
      props.onSend(prompt, form, undefined, { ...state.submit(), action });
    } else {
      legacy.current = state.submit();
      props.onSend(prompt, form, image);
    }
  };
  if (state.collapsed)
    return (
      <Button
        variant="ghost"
        size="sm"
        onClick={() => {
          state.collapse(false);
          requestAnimationFrame(() => field.current?.focus());
        }}
      >
        <ChevronUp aria-hidden />
        Show composer{props.goal?.running && ' · Goal active'}
        {state.occupied ? ' (draft)' : ''}
      </Button>
    );
  return (
    <>
      <SavedDraft state={state} />
      <form
        ref={attachments.form}
        onReset={() => legacy.current?.accepted()}
        onDragOver={(e) => {
          if (delivery) e.preventDefault();
        }}
        onDrop={(e) => {
          if (delivery && e.dataTransfer.files.length) {
            e.preventDefault();
            void attachments.add(Array.from(e.dataTransfer.files));
          }
        }}
        className="relative min-w-0 rounded-2xl border border-input bg-card p-2.5 shadow-sm transition-[border-color,box-shadow] focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/15"
        onSubmit={(event) => {
          if (event.target !== event.currentTarget) return;
          event.preventDefault();
          submit(event.currentTarget);
        }}
      >
        <SlashMenu groups={slash.groups} active={slash.active} onPick={slash.pick} />
        <MentionMenu groups={mention.groups} active={mention.active} onPick={mention.pick} />
        <DraftChips state={state} />
        {attachments.pending && (
          <Muted role="status" size="xs">
            Attaching files...
          </Muted>
        )}
        {image && (
          <div className="mb-2 flex items-center gap-2 px-1 text-xs">
            <img
              src={image.dataUrl}
              alt={`Selected image: ${image.name}`}
              className="max-h-16 max-w-24 rounded-md object-contain"
            />
            <span className="min-w-0 flex-1 truncate">{image.name}</span>
            <IconButton label="Remove image" icon={X} onClick={props.onClearImage} />
          </div>
        )}
        <div className="flex items-end gap-1">
          <Textarea
            ref={field}
            spellCheck={settings.spellcheck}
            aria-keyshortcuts={settings.shortcut === 'command' ? 'Meta+Enter' : 'Enter'}
            data-session-input
            name="prompt"
            aria-label={`Message ${props.sessionId}`}
            placeholder={
              props.answerAbove
                ? 'Answer above'
                : (ghost ??
                  `Message ${props.bot ? botLabel(props.bot) : 'the agent'}...   / commands   @ bots and files   $ skills`)
            }
            aria-description={ghost ? 'Suggested prompt: Tab or Right arrow takes it' : undefined}
            readOnly={state.loading}
            disabled={props.answerAbove}
            rows={1}
            autoFocus
            className="max-h-[min(15rem,30vh)] min-h-12 min-w-0 flex-1 resize-none border-0 bg-transparent px-1.5 py-1 text-foreground leading-6 shadow-none focus-visible:ring-0 md:text-[15px] dark:bg-transparent"
            value={text}
            onPaste={(event) => {
              if (delivery && event.clipboardData.files.length) {
                event.preventDefault();
                void attachments.add(Array.from(event.clipboardData.files));
              } else state.paste(event);
            }}
            onChange={(event) => {
              setText(event.target.value);
              setCaret(event.target.selectionStart);
            }}
            onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
            onKeyDown={(event) => {
              if (event.defaultPrevented) return;
              if (slash.onKeyDown(event) || mention.onKeyDown(event)) return;
              if (state.keys(event)) return;
              if (ghost && (event.key === 'Tab' || event.key === 'ArrowRight') && !event.shiftKey) {
                event.preventDefault();
                setText(ghost);
                return;
              }
              if (event.key === 'Escape' && props.stop?.working && !event.nativeEvent.isComposing) {
                event.preventDefault();
                props.stop.onStop();
                return;
              }
              if (!submitsPrompt(event, settings.shortcut)) return;
              event.preventDefault();
              if (event.currentTarget.form) submit(event.currentTarget.form);
            }}
          />
          {ghost && <Kbd className="mb-2 shrink-0">Tab</Kbd>}
        </div>
        <div className="mt-1 flex flex-wrap items-center gap-0.5 text-muted-foreground">
          <ComposerTools
            session={props.sessionId}
            state={state}
            files={attachments}
            delivery={Boolean(delivery)}
            pick={props.onPickImage}
            disabled={Boolean(busy)}
            goal={props.goal}
            send={
              <>
                <DraftButtons state={state} />
                {duringTurn && duringTurn.action !== 'queue' && state.occupied && (
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={busy}
                    onClick={(e) => {
                      if (e.currentTarget.form) submit(e.currentTarget.form, true);
                    }}
                  >
                    Queue
                  </Button>
                )}
                {stopping ? (
                  <Button
                    type="button"
                    size="icon-sm"
                    className="rounded-full bg-ring text-background hover:bg-ring/90"
                    disabled={stopping.stopping}
                    aria-label={stopping.stopping ? 'Stopping' : 'Stop'}
                    title="Stop (Esc)"
                    // A double click's second press would cut the turn that starts next.
                    onClick={(event) => event.detail < 2 && stopping.onStop()}
                  >
                    <Square aria-hidden className="size-3 fill-current" />
                  </Button>
                ) : (
                  <Button
                    type="submit"
                    size="icon-sm"
                    className="rounded-full bg-ring text-background hover:bg-ring/90"
                    disabled={busy}
                    aria-label={duringTurn?.label ?? 'Send'}
                  >
                    <ArrowUp aria-hidden />
                  </Button>
                )}
              </>
            }
            focus={() => field.current?.focus()}
          >
            {props.tools}
            {props.onGoals && (
              <IconButton icon={Target} label="Set or manage bot goals" onClick={props.onGoals} />
            )}
          </ComposerTools>
        </div>
        {asksOthers && (
          <Muted size="xs" className="px-2 pt-1">
            Send asks the mentioned bots now.
          </Muted>
        )}
        {duringTurn?.hint && !props.answerAbove && (
          <Muted size="xs" className="px-2 pt-1">
            {duringTurn.hint}
          </Muted>
        )}
        {props.midTurnNote && props.stop?.working && !props.answerAbove && (
          <Muted size="xs" className="px-2 pt-1">
            {props.midTurnNote}
          </Muted>
        )}
      </form>
    </>
  );
}
