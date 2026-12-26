import { use } from 'react';
import { cn } from '@/lib/utils';
import { ChatReading } from '../reading/reading';

/** When a chat row was written, as the hour and minute shown above its row. */
export function MessageTime(props: { at: string | null; side: 'left' | 'right' }) {
  if (!use(ChatReading).settings.timestamps || !props.at) return null;
  return (
    <time
      dateTime={props.at}
      className={cn(
        '-top-5 absolute text-muted-foreground text-xs',
        props.side === 'right' ? 'right-1' : 'left-0',
      )}
    >
      {new Date(props.at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
    </time>
  );
}
