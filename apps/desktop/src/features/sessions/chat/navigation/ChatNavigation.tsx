import { ArrowDown, ArrowUp, CornerLeftUp, Search, Settings2, X } from 'lucide-react';
import { use, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import { ReadingDialog } from '../reading/ReadingDialog';
import { ChatReading } from '../reading/reading';
import type { turns } from './history';
import type { useChatFind } from './useChatFind';

type Turn = ReturnType<typeof turns>[number];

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
  const [dialog, setDialog] = useState(false);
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
        <IconButton label="Chat settings" icon={Settings2} onClick={() => setDialog(true)} />
        {dialog && <ReadingDialog close={() => setDialog(false)} />}
      </div>
      {settings.minimap && turns.length > 1 && (
        <nav
          aria-label="Turn minimap"
          className="absolute top-10 right-1 bottom-3 z-10 flex w-4 flex-col justify-center"
        >
          {turns.map((turn, i) => (
            <Tooltip key={turn.id}>
              <TooltipTrigger asChild>
                <button
                  type="button"
                  aria-label={`Turn ${i + 1}: ${turn.text.slice(0, 90)}`}
                  aria-current={active === turn ? 'step' : undefined}
                  tabIndex={(active ?? turns[0]) === turn ? 0 : -1}
                  className="group flex min-h-0 max-h-5 flex-1 items-center justify-end rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  onClick={() => jump(turn.id)}
                  onKeyDown={(e) => {
                    const next = (
                      {
                        ArrowUp: i - 1,
                        ArrowDown: i + 1,
                        Home: 0,
                        End: turns.length - 1,
                      } as Record<string, number>
                    )[e.key];
                    if (next === undefined) return;
                    e.preventDefault();
                    e.currentTarget.closest('nav')?.querySelectorAll('button')[next]?.focus();
                  }}
                >
                  <span
                    className={cn(
                      'h-0.5 max-h-full rounded-full group-hover:w-4 group-focus-visible:w-4',
                      active === turn ? 'w-3 bg-primary' : 'w-2 bg-muted-foreground/50',
                    )}
                  />
                </button>
              </TooltipTrigger>
              <TooltipContent side="left" className="line-clamp-5 break-words">
                {turn.text.slice(0, 500)}
              </TooltipContent>
            </Tooltip>
          ))}
        </nav>
      )}
    </TooltipProvider>
  );
}
