import { ArrowDown, ArrowUp, ChevronDown, CornerLeftUp, Search, Settings2, X } from 'lucide-react';
import { use, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip';
import { MessageContext } from '../actions/useMessageActions';
import { ReadingDialog } from '../reading/ReadingDialog';
import { ChatReading } from '../reading/reading';
import type { Turn } from './history';
import { TurnMinimap } from './TurnMinimap';
import type { useChatFind } from './useChatFind';

export function ChatNavigation(props: {
  turns: Turn[];
  first: number;
  jump: (id: string) => void;
  searching: boolean;
  find: ReturnType<typeof useChatFind>;
  loading: boolean;
  retry?: () => void;
}) {
  const { settings } = use(ChatReading);
  const actions = use(MessageContext);
  const [local, setLocal] = useState(false);
  const dialog = actions?.tools?.settings ?? local;
  const setDialog = actions?.tools?.showSettings ?? setLocal;
  const { find, turns, first, jump } = props;
  const { current, query } = find;
  const active = [...turns].reverse().find((t) => t.index <= first);
  const sticky = settings.sticky && active && active.index < first;
  return (
    <TooltipProvider>
      <div className="flex min-h-9 shrink-0 items-center gap-1 px-3">
        {props.searching ? (
          <search className="mx-auto flex min-w-0 flex-1 items-center gap-1">
            <Input
              size="sm"
              ref={find.input}
              aria-label="Find in chat"
              placeholder="Find in chat"
              autoFocus
              className="min-w-12 max-w-64"
              value={query}
              onChange={(e) => find.change(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                  e.preventDefault();
                  find.step(e.shiftKey ? -1 : 1);
                }
              }}
            />
            <span role="status" className="shrink-0 text-muted-foreground text-xs tabular-nums">
              {props.loading
                ? 'Reading history'
                : `${find.count ? find.index + 1 : 0} of ${find.count}`}
            </span>
            {props.retry && (
              <Button size="sm" variant="ghost" onClick={props.retry}>
                Try again
              </Button>
            )}
            <IconButton
              size="icon-xs"
              label="Previous match"
              icon={ArrowUp}
              disabled={!find.count}
              onClick={() => find.step(-1)}
            />
            <IconButton
              size="icon-xs"
              label="Next match"
              icon={ArrowDown}
              disabled={!find.count}
              onClick={() => find.step(1)}
            />
            {current && (
              <span className="min-w-0 flex-1 truncate text-muted-foreground text-xs">
                {current.text.slice(Math.max(0, current.start - 22), current.start)}
                <mark className="rounded bg-state-waiting/40 text-foreground">
                  {current.text.slice(current.start, current.start + query.length)}
                </mark>
                {current.text.slice(
                  current.start + query.length,
                  current.start + query.length + 48,
                )}
              </span>
            )}
            <IconButton size="icon-xs" label="Close find" icon={X} onClick={find.close} />
          </search>
        ) : (
          <>
            {sticky && (
              <>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      size="sm"
                      variant="ghost"
                      className="min-w-0 justify-start text-muted-foreground"
                      aria-label="Jump back to prompt"
                      onClick={() => jump(active.id)}
                    >
                      <CornerLeftUp aria-hidden />
                      <span className="truncate">{active.text}</span>
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent className="max-h-60 max-w-sm overflow-auto whitespace-pre-wrap break-words">
                    {active.text}
                  </TooltipContent>
                </Tooltip>
                <Popover key={active.id}>
                  <PopoverTrigger asChild>
                    <IconButton size="icon-xs" icon={ChevronDown} label="Expand prompt" />
                  </PopoverTrigger>
                  <PopoverContent
                    align="start"
                    aria-label="Full prompt"
                    className="max-h-[40vh] w-96 max-w-[90vw] overflow-auto whitespace-pre-wrap text-sm [overflow-wrap:anywhere] focus-visible:ring-2 focus-visible:ring-ring"
                  >
                    {active.prompt}
                  </PopoverContent>
                </Popover>
              </>
            )}
            <IconButton
              className="ml-auto"
              label="Find in chat"
              aria-keyshortcuts="Meta+F"
              icon={Search}
              onClick={find.begin}
            />
          </>
        )}
        {actions?.unread && (
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              if (actions.unread) jump(actions.unread);
              actions.markUnread(undefined);
            }}
          >
            Jump to unread
          </Button>
        )}
        <IconButton label="Chat settings" icon={Settings2} onClick={() => setDialog(true)} />
        {dialog && <ReadingDialog close={() => setDialog(false)} />}
      </div>
      {settings.minimap && turns.length > 1 && (
        <TurnMinimap turns={turns} active={active} jump={jump} />
      )}
    </TooltipProvider>
  );
}
