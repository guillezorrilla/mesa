import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { ChevronDown, ChevronUp } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { keyCaps } from '@/lib/keyboard/shortcutKeys';
import type { ItemSteps } from './itemSteps';

/** The item's place in the list it was opened from, and the ones before and after it. */
export function ItemStepper({ steps }: { steps: ItemSteps }) {
  const step = (name: string, shortcut: string) => `${name} (${keyCaps(shortcut).join('')})`;
  return (
    <div className="flex shrink-0 items-center text-muted-foreground text-xs">
      <span className="px-1 tabular-nums">
        {steps.at + 1} / {steps.count}
      </span>
      <IconButton
        label="Previous item"
        title={step('Previous item', FIXED_SHORTCUTS.previousItem)}
        icon={ChevronUp}
        disabled={!steps.previous}
        onClick={steps.previous}
      />
      <IconButton
        label="Next item"
        title={step('Next item', FIXED_SHORTCUTS.nextItem)}
        icon={ChevronDown}
        disabled={!steps.next}
        onClick={steps.next}
      />
    </div>
  );
}
