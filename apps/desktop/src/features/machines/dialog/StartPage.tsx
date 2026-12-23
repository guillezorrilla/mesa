import { ChevronRight, Compass, FileKey2 } from 'lucide-react';
import { CHOICE_CARD } from '@/components/controls/ChoiceCards';
import { Muted } from '@/components/text/Muted';
import { cn } from '@/lib/utils';
import { keptDraft } from '../guide/draft';
import type { PageProps } from './MachineDialog';
import { MachinePage } from './MachinePage';

/** Add machine's first question: with the guide, or from the SSH config. */
export function StartPage({ onView }: PageProps) {
  const name = keptDraft().values.name;
  const ways = [
    {
      view: 'guide',
      icon: Compass,
      title: 'Guide me',
      line: name
        ? `Go on with ${name} where you left it`
        : 'Make a machine at Google, Amazon, Microsoft or Hetzner, or connect one you have. Step by step.',
    },
    {
      view: 'pick',
      icon: FileKey2,
      title: 'Use my SSH config',
      line: 'You connect with SSH already. Pick a name from ~/.ssh/config.',
    },
  ] as const;
  return (
    <MachinePage
      title="Add machine"
      line="Mesa runs on another computer, so its sessions go on while this Mac sleeps."
    >
      <div className="grid gap-3">
        {ways.map(({ view, icon: Icon, title, line }) => (
          <button
            key={view}
            type="button"
            data-testid={`way-${view}`}
            onClick={() => onView({ view })}
            className={cn(
              CHOICE_CARD,
              'flex items-center gap-4 py-4 text-left hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring',
            )}
          >
            <Icon aria-hidden className="size-5 shrink-0 text-muted-foreground" />
            <span className="min-w-0 flex-1 space-y-0.5">
              <span className="block text-sm font-medium">{title}</span>
              <Muted size="xs">{line}</Muted>
            </span>
            <ChevronRight aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          </button>
        ))}
      </div>
    </MachinePage>
  );
}
