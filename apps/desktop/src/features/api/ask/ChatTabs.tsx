import { TabLine } from '@/components/controls/TabLine';
import type { AskProps } from './useAsk';

export function ChatTabs({ tabs, selected, selectChat, submission }: AskProps) {
  return (
    <fieldset
      disabled={submission.acting}
      className="max-h-28 min-w-0 shrink-0 overflow-auto border-b p-2"
    >
      <TabLine
        label="Request chats"
        look="pill"
        className="flex-wrap [&>button]:min-w-0 [&>button]:flex-1 [&>button]:basis-20 [&>button]:px-2"
        value={String(selected)}
        onChange={(index) => selectChat(Number(index))}
        tabs={tabs.map((tab, index) => {
          const first = tab.conversations.find((chat) => chat.session === tab.active)?.turns[0]
            ?.question;
          return [
            String(index),
            <span key={tab.active ?? 'draft'} className="block truncate text-xs" title={first}>
              Chat {index + 1}
              {first && tabs.length < 3 && ` · ${first}`}
            </span>,
          ];
        })}
      />
    </fieldset>
  );
}
