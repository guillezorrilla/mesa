import { X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import type { AskProps } from './useAsk';

export function ChatTabs({ tabs, selected, selectChat, closeChat, submission }: AskProps) {
  return (
    <fieldset
      disabled={submission.acting}
      className="max-h-28 min-w-0 shrink-0 overflow-auto border-b p-2"
    >
      <div role="tablist" aria-label="Request chats" className="flex flex-wrap gap-1">
        {tabs.map((tab, index) => {
          const name = `Chat ${tab.id}`;
          const first = tab.conversations.find((chat) => chat.session === tab.active)?.turns[0]
            ?.question;
          return (
            <div
              key={tab.id}
              aria-current={index === selected}
              className="group/tab relative flex min-w-0 flex-1 basis-20 rounded-md text-muted-foreground hover:text-foreground aria-current:bg-picked aria-current:text-foreground"
            >
              <Button
                type="button"
                variant="ghost"
                size="sm"
                role="tab"
                aria-selected={index === selected}
                title={first}
                className="min-w-0 flex-1 px-7 font-normal text-xs hover:bg-transparent focus-visible:ring-inset"
                onClick={() => selectChat(index)}
              >
                <span className="truncate">
                  {name}
                  {first && tabs.length < 3 && ` · ${first}`}
                </span>
              </Button>
              {tabs.length > 1 && (
                <IconButton
                  icon={X}
                  size="icon-xs"
                  label={`Close ${name}`}
                  className="absolute inset-y-0 right-1 my-auto opacity-0 focus-visible:opacity-100 focus-visible:ring-inset group-focus-within/tab:opacity-100 group-hover/tab:opacity-100"
                  onClick={(event) => {
                    event.currentTarget
                      .closest('[role=tablist]')
                      ?.querySelector<HTMLElement>('[aria-selected=true]')
                      ?.focus();
                    closeChat(index);
                  }}
                />
              )}
            </div>
          );
        })}
      </div>
    </fieldset>
  );
}
