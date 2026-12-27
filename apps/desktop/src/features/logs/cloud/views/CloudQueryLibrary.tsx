import { Library } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { CloudLogsSection, type LibraryProps } from './CloudLogsSection';

export function CloudQueryLibrary(props: LibraryProps) {
  const [open, setOpen] = useState(false);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button variant="ghost" size="sm" aria-label="Query library">
          <Library aria-hidden /> Query library
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="end"
        aria-label="Query library"
        className="max-h-[var(--radix-popover-content-available-height)] w-80 overflow-y-auto"
      >
        <CloudLogsSection
          view={props.view}
          recent={props.recent}
          onView={(view) => {
            setOpen(false);
            props.onView(view);
          }}
        />
      </PopoverContent>
    </Popover>
  );
}
