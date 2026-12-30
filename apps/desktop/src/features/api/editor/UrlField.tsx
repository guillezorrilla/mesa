import type { ApiPair } from '@mesa/core/browser';
import { useId, useRef, useState } from 'react';
import { MenuRow } from '@/components/controls/MenuRow';
import { Input } from '@/components/ui/input';
import { effectiveVariables, needsValue, type VariableScope } from './variables/scope';
import { VariableMenu } from './variables/VariableMenu';

export function UrlField({
  url,
  variables,
  scope,
  onChange,
}: {
  url: string;
  variables: ApiPair[];
  scope?: VariableScope;
  onChange: (value: string) => void;
}) {
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const [cursor, setCursor] = useState(0);
  const [index, setIndex] = useState(0);
  const known = effectiveVariables(variables);
  const parts = url.split(/(\{\{[^{}]+\}\})/);
  const tokens = [
    ...new Set(
      parts
        .filter((_, i) => i % 2)
        .map((part) => part.slice(2, -2).trim())
        .filter(Boolean),
    ),
  ];
  const inspect = scope && tokens.length > 0;
  const fragment = /\{\{([^{}]*)$/.exec(url.slice(0, cursor));
  const matches = fragment
    ? [...known.keys()].filter((key) =>
        key.toLowerCase().startsWith(fragment[0].slice(2).trimStart().toLowerCase()),
      )
    : [];
  const selected = index < matches.length ? index : 0;
  const open = !!fragment;

  function locate(field: HTMLInputElement) {
    setCursor(field.selectionStart ?? 0);
    setIndex(0);
  }

  function insert(key: string) {
    if (!fragment) return;
    const prefix = `${url.slice(0, fragment.index)}{{${key}}}`;
    onChange(prefix + url.slice(cursor).replace(/^[^{}\s/?&#]*\}\}/, ''));
    setCursor(0);
    // The field's own window: the app's draws no frame while it is hidden.
    input.current?.ownerDocument.defaultView?.requestAnimationFrame(() =>
      input.current?.setSelectionRange(prefix.length, prefix.length),
    );
  }

  return (
    <div className="@container/url relative min-w-0 flex-1 border-l">
      <Input
        ref={input}
        data-request-url=""
        role="combobox"
        aria-label="Request URL"
        aria-autocomplete="list"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        aria-activedescendant={matches.length ? id + selected : undefined}
        autoComplete="off"
        spellCheck={false}
        placeholder="Enter URL or type {{ for variables"
        className={`peer h-9 rounded-none border-0 font-mono shadow-none focus-visible:ring-inset dark:bg-transparent ${inspect ? 'pr-10' : ''}`}
        value={url}
        onChange={(e) => {
          onChange(e.target.value);
          locate(e.target);
        }}
        onSelect={(e) => locate(e.currentTarget)}
        onBlur={() => setCursor(0)}
        onKeyDown={(e) => {
          if (!open) return;
          if (e.key === 'Enter') e.preventDefault();
          if (e.nativeEvent.isComposing || e.metaKey || e.ctrlKey || e.shiftKey) return;
          if (e.key === 'Escape') {
            e.preventDefault();
            e.stopPropagation();
            setCursor(0);
          } else if (!matches.length) return;
          else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
            e.preventDefault();
            const next =
              (selected + (e.key === 'ArrowUp' ? -1 : 1) + matches.length) % matches.length;
            setIndex(next);
            e.currentTarget.ownerDocument
              .getElementById(id + next)
              ?.scrollIntoView?.({ block: 'nearest' });
          } else if (e.key === 'Enter' || e.key === 'Tab') {
            e.preventDefault();
            const key = matches[selected];
            if (key) insert(key);
          }
        }}
      />
      {parts.length > 1 && (
        <div
          className={`pointer-events-none absolute inset-0 truncate bg-background px-3 font-mono text-sm leading-9 whitespace-pre peer-focus:hidden @max-[11rem]/url:hidden ${inspect ? 'pr-10' : ''}`}
        >
          {parts.map((part, i) => {
            const name = i % 2 ? part.slice(2, -2).trim() : '';
            const color = needsValue(known.get(name)?.row.value)
              ? 'rounded-sm bg-state-failed/10 text-state-failed underline decoration-dotted'
              : 'rounded-sm bg-state-working/10 text-state-working ring-1 ring-state-working/30 ring-inset';
            return (
              // biome-ignore lint/suspicious/noArrayIndexKey: Identical adjacent tokens need distinct anchors.
              <span key={`${i}-${part}`}>
                {scope && name ? (
                  <VariableMenu scope={scope} token={part} names={tokens} className={color} />
                ) : (
                  <span aria-hidden className={name ? color : undefined}>
                    {part}
                  </span>
                )}
              </span>
            );
          })}
        </div>
      )}
      {inspect && <VariableMenu scope={scope} names={tokens} />}
      {open && (
        <div
          id={id}
          role="listbox"
          aria-label="Variables"
          className="absolute top-full z-20 mt-2 max-h-44 w-full max-w-sm overflow-auto rounded-lg border bg-popover p-1.5 shadow-lg"
        >
          {!matches.length && (
            <div
              role="option"
              tabIndex={-1}
              aria-selected={false}
              aria-disabled
              className="p-2 text-muted-foreground text-xs"
            >
              Unknown variable
            </div>
          )}
          {matches.map((key, i) => (
            <MenuRow
              id={id + i}
              key={key}
              role="option"
              aria-selected={i === selected}
              tabIndex={-1}
              className="font-mono text-state-working aria-selected:bg-picked"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => insert(key)}
            >
              <span className="truncate">{`{{${key}}}`}</span>
            </MenuRow>
          ))}
        </div>
      )}
    </div>
  );
}
