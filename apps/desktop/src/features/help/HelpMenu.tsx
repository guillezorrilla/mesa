import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { BookOpen, CircleHelp, Info, Keyboard, MessageSquare } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { useToast } from '@/components/status/Toast';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { keyCaps } from '@/lib/keyboard/shortcutKeys';

/** The header's help menu: keyboard shortcuts, Mesa's command reference, feedback, and About Mesa. */
export function HelpMenu(props: {
  onShortcuts: () => void;
  onReference: () => void;
  onFeedback: () => void;
}) {
  const { menu } = usePlatform();
  const toast = useToast();
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton data-testid="nav-help" icon={CircleHelp} label="Help" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-64">
        <DropdownMenuItem onSelect={props.onShortcuts}>
          <Keyboard aria-hidden className="size-4" /> Keyboard shortcuts
          <span className="ml-auto text-xs text-muted-foreground">
            ({keyCaps(FIXED_SHORTCUTS.keyboardShortcuts).join('')})
          </span>
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={props.onReference}>
          <BookOpen aria-hidden className="size-4" /> Command reference
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={props.onFeedback}>
          <MessageSquare aria-hidden className="size-4" /> Send feedback
        </DropdownMenuItem>
        <DropdownMenuItem
          onSelect={() => void menu.about().catch(() => toast('Could not open About Mesa'))}
        >
          <Info aria-hidden className="size-4" /> About Mesa
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
