import { Copy, CopyPlus, FileText, Pencil } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import { lineOf, sourceOf } from './sourceOf';

/** The menu of the rendered text: copies what is selected, or the file, and edits at a place. */
export function RenderedMenu(props: {
  text: string;
  onCopy: (text: string, what: string) => void;
  onEdit: (line: number | undefined) => void;
  children: ReactNode;
}) {
  const { text, onCopy } = props;
  const [asked, setAsked] = useState<{ words: string; source: string; line?: number }>();
  const items = [
    ['Copy', Copy, asked?.words, 'the text'],
    ['Copy as Markdown', CopyPlus, asked?.source, 'the Markdown'],
    ['Copy all', FileText, text, 'the whole file'],
  ] as const;
  return (
    <ContextMenu>
      <ContextMenuTrigger
        asChild
        onContextMenu={(event) => {
          // Read before the menu takes the keyboard, and the selection with it.
          const selection = window.getSelection();
          const range = selection?.rangeCount ? selection.getRangeAt(0) : undefined;
          const inside = range && event.currentTarget.contains(range.commonAncestorContainer);
          // The selection's own text keeps the cells of a table apart.
          const words = (inside && selection?.toString()) || '';
          const line = lineOf(event.target, text);
          setAsked({ words, source: words && range ? sourceOf(range, text) : '', line });
        }}
      >
        {props.children}
      </ContextMenuTrigger>
      <ContextMenuContent className="w-52">
        {items.map(([label, Icon, copied, what]) => (
          <ContextMenuItem
            key={label}
            disabled={!copied}
            onSelect={() => copied && onCopy(copied, what)}
          >
            <Icon aria-hidden className="size-4 shrink-0" />
            {label}
          </ContextMenuItem>
        ))}
        <ContextMenuSeparator />
        <ContextMenuItem onSelect={() => props.onEdit(asked?.line)}>
          <Pencil aria-hidden className="size-4 shrink-0" />
          Edit here
        </ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}
