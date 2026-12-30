import { MarkdownView } from '@/components/text/MarkdownView';
import { NEW_LINES, PROSE } from '@/components/text/prose';
import { cn } from '@/lib/utils';
import { citedMarkdown } from '../entries/cloudLines';

/** What the agent wrote, as Markdown, each cited entry a button that shows it. */
export function AskText(props: {
  text: string;
  cited?: readonly string[];
  onCite?: (id: string) => void;
}) {
  return (
    <div className={cn(PROSE, NEW_LINES)}>
      <MarkdownView
        words
        text={citedMarkdown(props.text, new Set(props.cited))}
        link={(href, children) =>
          href.startsWith('#') && (
            <button
              type="button"
              title="Show this entry"
              className="mx-0.5 rounded bg-state-working/15 px-1 font-mono text-[11px] hover:bg-state-working/25 focus-visible:outline-2 focus-visible:outline-ring"
              onClick={() => props.onCite?.(decodeURIComponent(href.slice(1)))}
            >
              {children}
            </button>
          )
        }
      />
    </div>
  );
}
