import { ChevronDown, ChevronUp, Search, X } from 'lucide-react';
import { Fragment, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ColouredCode } from '@/components/text/markdown/ColouredCode';
import { Input } from '@/components/ui/input';
import { prettyLimit } from '../prettyJson';

const codeStyle =
  'font-mono text-[13px] leading-[22px] whitespace-pre-wrap [overflow-wrap:anywhere]';

function matches(body: string, query: string) {
  const literal = query.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const pattern = new RegExp(literal, 'giu');
  // Keep at most 4096 checkpoints. A step only rescans from the nearest one.
  const stride = Math.max(1024, Math.ceil(body.length / 4096));
  const checkpoints: number[] = [];
  let count = 0;
  while (query && pattern.test(body)) {
    if (count % stride === 0) checkpoints.push(pattern.lastIndex - query.length);
    count++;
  }
  return {
    count,
    slice(first: number, end: number) {
      const page = Math.floor(first / stride);
      const cursor = new RegExp(pattern);
      cursor.lastIndex = checkpoints[page] ?? 0;
      const starts: number[] = [];
      for (let i = page * stride; i < Math.min(count, end) && cursor.test(body); i++) {
        if (i >= first) starts.push(cursor.lastIndex - query.length);
      }
      return starts;
    },
  };
}

export function ResponseSearch({
  body,
  json,
  find,
  search,
}: {
  body: string;
  json: boolean;
  find: boolean;
  search: (open: boolean) => void;
}) {
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const hits = matches(body, find ? query : '');
  const count = hits.count;
  const at = index < count ? index : 0;
  function change(value: string) {
    setQuery(value);
    setIndex(0);
  }
  function step(by: number) {
    if (count) setIndex((at + by + count) % count);
  }

  // Bound the number of DOM nodes for dense matches while keeping every hit navigable.
  const first = Math.max(0, at - 500);
  const visible = hits.slice(first, at + 501);
  return (
    <>
      {!find ? (
        <IconButton label="Find in response" icon={Search} onClick={() => search(true)} />
      ) : (
        <search className="flex shrink-0 items-center gap-1 pb-2">
          <Input
            ref={(node) => {
              node?.focus();
            }}
            maxLength={256}
            type="search"
            size="sm"
            className="max-w-64"
            aria-label="Find in response"
            placeholder="Find in response"
            spellCheck={false}
            value={query}
            onChange={(event) => change(event.target.value)}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              if (event.key === 'Enter') step(event.shiftKey ? -1 : 1);
              else if (event.key === 'Escape') {
                change('');
                search(false);
              } else return;
              event.preventDefault();
              event.stopPropagation();
            }}
          />
          <span role="status" className="shrink-0 px-1 text-xs text-muted-foreground tabular-nums">
            {query && (count ? `${at + 1} of ${count}` : 'No matches')}
          </span>
          <IconButton
            label="Previous match"
            size="icon-xs"
            icon={ChevronUp}
            disabled={!count}
            onClick={() => step(-1)}
          />
          <IconButton
            label="Next match"
            size="icon-xs"
            icon={ChevronDown}
            disabled={!count}
            onClick={() => step(1)}
          />
          <IconButton
            label="Close search"
            icon={X}
            onClick={() => {
              change('');
              search(false);
            }}
          />
        </search>
      )}
      <div className="min-h-0 overflow-auto">
        {count ? (
          <pre className={codeStyle}>
            {visible.map((start, i) => {
              const active = first + i === at;
              return (
                <Fragment key={start}>
                  {body.slice(i ? (visible[i - 1] ?? 0) + query.length : 0, start)}
                  <mark
                    aria-current={active}
                    ref={
                      active ? (node) => node?.scrollIntoView?.({ block: 'nearest' }) : undefined
                    }
                    className={
                      active
                        ? 'bg-primary text-primary-foreground'
                        : 'bg-state-waiting/35 text-inherit'
                    }
                  >
                    {body.slice(start, start + query.length)}
                  </mark>
                </Fragment>
              );
            })}
            {body.slice((visible.at(-1) ?? 0) + query.length)}
          </pre>
        ) : body.length > prettyLimit ? (
          <pre className={codeStyle}>{body}</pre>
        ) : (
          <ColouredCode language={json ? 'json' : undefined} className={codeStyle} code={body} />
        )}
      </div>
    </>
  );
}
