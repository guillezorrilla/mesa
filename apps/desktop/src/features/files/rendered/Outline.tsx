import { Muted } from '@/components/text/Muted';
import { cn } from '@/lib/utils';
import type { Heading } from './useOutline';

/** The headings beside the text, the one being read marked. */
export function Outline(props: { headings: readonly Heading[]; current: number }) {
  const { headings } = props;
  const top = Math.min(...headings.map(({ level }) => level));
  return (
    <nav aria-label="Outline" className="w-44 shrink-0 overflow-y-auto border-r px-2 py-3 text-xs">
      {!headings.length && <Muted size="xs">No headings.</Muted>}
      <ul>
        {headings.map(({ text, level, element }, index) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: two headings may read the same.
          <li key={index} style={{ paddingLeft: (level - top) * 10 }}>
            <button
              type="button"
              aria-current={index === props.current ? 'location' : undefined}
              className={cn(
                'w-full truncate rounded-sm px-1.5 py-1 text-left text-muted-foreground outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/80',
                index === props.current && 'bg-picked text-foreground',
              )}
              title={text}
              onClick={() => element.scrollIntoView({ block: 'start' })}
            >
              {text}
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}
