import {
  Archive,
  AtSign,
  BookOpen,
  Camera,
  ChevronDown,
  Database,
  Ellipsis,
  Goal,
  Mic,
  Paperclip,
  PenLine,
  Plus,
  Settings2,
  Slash,
  Sparkles,
} from 'lucide-react';
import { type ReactNode, use, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { useToast } from '@/components/status/Toast';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { MessageContext } from '../actions/useMessageActions';
import type { useAttachments } from '../composer/useAttachments';
import type { useDraft } from '../composer/useDraft';
import { SpeakingReplies, VoiceItems } from '../voice/VoiceMenu';
import { GoalPopover } from './GoalPopover';
import { PromptReviewDialog } from './PromptReviewDialog';
import { SketchDialog } from './SketchDialog';
import type { useChatGoal } from './useChatGoal';
import { destinations } from './useChatTools';

export function ComposerTools({
  state,
  session,
  files,
  pick,
  delivery,
  disabled,
  goal,
  children,
  send,
  focus,
}: {
  state: ReturnType<typeof useDraft>;
  session: string;
  files: ReturnType<typeof useAttachments>;
  pick?: () => void;
  delivery: boolean;
  disabled: boolean;
  goal?: ReturnType<typeof useChatGoal>;
  children: ReactNode;
  send: ReactNode;
  focus: () => void;
}) {
  const tools = use(MessageContext)?.tools;
  const toast = useToast();
  const [dialog, show] = useState<'voice' | 'rewrite' | 'sketch'>();
  const close = () => {
    show(undefined);
    requestAnimationFrame(focus);
  };
  const insert = (token: string) => {
    const text = state.draft.text;
    if (token === '/' && text) {
      toast('Stash the current draft to start a command.', 'alert');
      return;
    }
    state.setText(text + (text && !/\s$/.test(text) ? ' ' : '') + token);
    requestAnimationFrame(focus);
  };
  const screenshot = async () => {
    try {
      for (const item of await navigator.clipboard.read()) {
        const type = item.types.find((t) => t === 'image/png');
        if (type) {
          await files.add([new File([await item.getType(type)], 'Screenshot.png', { type })]);
          return;
        }
      }
    } catch {
      /* A webview may allow only a direct paste. */
    }
    toast(
      'Capture with Control+Shift+Command+4, then paste the screenshot into the draft.',
      'alert',
    );
    focus();
  };
  const voice = () => show('voice');
  const unavailable = !tools?.supported;
  const rewrite = () => show('rewrite');
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <IconButton
            label={pick && !delivery ? 'Attach image' : 'Add context'}
            icon={Plus}
            disabled={disabled}
          />
        </DropdownMenuTrigger>
        <DropdownMenuContent side="top" align="start" className="w-56 [&_svg]:size-4">
          {(delivery || pick) && (
            <DropdownMenuItem onSelect={() => (delivery ? void files.pick() : pick?.())}>
              <Paperclip />
              {delivery ? 'Attach file' : 'Attach image'}
            </DropdownMenuItem>
          )}
          {delivery && (
            <>
              <DropdownMenuItem onSelect={() => void screenshot()}>
                <Camera />
                Screenshot from clipboard
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => show('sketch')}>
                <PenLine />
                Sketch
              </DropdownMenuItem>
            </>
          )}
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={() => insert('@')}>
            <AtSign />
            Bots and files
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => insert('$')}>
            <BookOpen />
            Skills
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => insert('/')}>
            <Slash />
            Commands
          </DropdownMenuItem>
          {tools?.open && (
            <DropdownMenuItem onSelect={() => tools.open?.('Memory')}>
              <Database />
              Knowledge
            </DropdownMenuItem>
          )}
          <DropdownMenuSeparator />
          <DropdownMenuItem disabled={!state.stash && !state.occupied} onSelect={state.swap}>
            <Archive />
            {state.stash ? (state.occupied ? 'Swap with stash' : 'Restore stash') : 'Stash prompt'}
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => state.collapse(true)}>
            <ChevronDown />
            Collapse composer
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {children}
      {goal && <GoalPopover control={goal} />}
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <IconButton icon={Ellipsis} label="More tools" />
        </DropdownMenuTrigger>
        <DropdownMenuContent
          side="top"
          align="start"
          className="w-52 [&_svg]:size-4 max-h-[var(--radix-dropdown-menu-content-available-height)] overflow-y-auto"
        >
          <DropdownMenuItem disabled={disabled} onSelect={voice}>
            <Mic />
            Dictation
          </DropdownMenuItem>
          <VoiceItems />
          <DropdownMenuItem disabled={disabled || unavailable} onSelect={rewrite}>
            <Sparkles />
            Optimize prompt{unavailable && ' (Claude or Codex)'}
          </DropdownMenuItem>
          {goal && (
            <DropdownMenuItem onSelect={() => goal.setOpen(true)}>
              <Goal />
              Set a goal
            </DropdownMenuItem>
          )}
          {tools?.open && (
            <>
              <DropdownMenuSeparator />
              {destinations.map(([name, Icon]) => (
                <DropdownMenuItem key={name} onSelect={() => tools.open?.(name)}>
                  <Icon />
                  {name}
                </DropdownMenuItem>
              ))}
            </>
          )}
          <DropdownMenuSeparator />
          {tools && (
            <DropdownMenuItem onSelect={() => tools.showSettings(true)}>
              <Settings2 />
              Chat settings
            </DropdownMenuItem>
          )}
          <DropdownMenuItem onSelect={() => state.collapse(true)}>
            <ChevronDown />
            Collapse composer
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <div className="ml-auto flex flex-wrap justify-end items-center gap-0.5">
        <SpeakingReplies />
        <IconButton icon={Mic} label="Dictation" disabled={disabled} onClick={voice} />
        <IconButton
          icon={Sparkles}
          label="Optimize prompt"
          disabled={disabled || unavailable}
          onClick={rewrite}
        />
        {send}
      </div>
      {dialog === 'sketch' ? (
        <SketchDialog close={close} add={files.add} />
      ) : (
        dialog && (
          <PromptReviewDialog
            session={session}
            voice={dialog === 'voice'}
            draft={dialog === 'voice' ? state.draft.text : state.prompt}
            apply={(next) => {
              if (state.setText(next)) close();
            }}
            close={close}
          />
        )
      )}
    </>
  );
}
