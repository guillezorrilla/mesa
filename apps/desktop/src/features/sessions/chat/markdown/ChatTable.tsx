import { Maximize2, Minimize2 } from 'lucide-react';
import { type ReactNode, use } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { cn } from '@/lib/utils';
import { ChatReading } from '../reading/reading';

export function ChatTable({ children }: { children: ReactNode }) {
  const {
    settings: { wideTables: wide },
    save,
  } = use(ChatReading);
  return (
    <div>
      <div className="flex justify-end">
        <IconButton
          size="icon-xs"
          icon={wide ? Minimize2 : Maximize2}
          label={wide ? 'Fit table' : 'Widen table'}
          active={wide}
          onClick={() => save({ wideTables: !wide })}
        />
      </div>
      <div
        className={cn(
          'overflow-x-auto',
          wide &&
            'mx-[min(0px,calc(50%_-_50cqw_+_1.5rem))] [&_table]:min-w-max [&_td]:whitespace-nowrap',
        )}
      >
        {children}
      </div>
    </div>
  );
}
