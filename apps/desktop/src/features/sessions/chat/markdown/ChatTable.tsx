import { Maximize2, Minimize2 } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { cn } from '@/lib/utils';

export function ChatTable({ children }: { children: ReactNode }) {
  const [wide, setWide] = useState(false);
  return (
    <div>
      <div className="flex justify-end">
        <IconButton
          size="icon-xs"
          icon={wide ? Minimize2 : Maximize2}
          label={wide ? 'Fit table' : 'Widen table'}
          active={wide}
          onClick={() => setWide(!wide)}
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
