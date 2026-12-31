import type { ApiPair } from '@mesa/core/browser';
import { type ComponentProps, createContext, use, useEffect, useId, useState } from 'react';
import { MenuRow } from '@/components/controls/MenuRow';
import { Popover, PopoverAnchor, PopoverContent } from '@/components/ui/popover';
import { effectiveVariables } from './scope';

const Variables = createContext<ApiPair[]>([]);
export const useVariables = () => effectiveVariables(use(Variables));

type Field = HTMLInputElement | HTMLTextAreaElement;
type Hint = {
  field: Field;
  start: number;
  end: number;
  typed: string;
  anchor: { getBoundingClientRect: () => DOMRect };
};

/** Under the field, or under the caret's line in one of several lines. */
function anchorOf(field: Field, caret: number) {
  const line = field.value.slice(0, caret).split('\n').length;
  return {
    getBoundingClientRect: () => {
      const box = field.getBoundingClientRect();
      if (field.tagName !== 'TEXTAREA') return box;
      const style = field.ownerDocument.defaultView?.getComputedStyle(field);
      // shortcut: a wrapped line counts as one, so the list can open above the caret; measure the
      // caret when that gets in the way.
      const down =
        Number.parseFloat(style?.paddingTop || '0') +
        line * Number.parseFloat(style?.lineHeight || '20') -
        field.scrollTop;
      return new DOMRect(box.x, box.y, box.width, Math.max(0, Math.min(down, box.height)));
    },
  };
}

/** The variable being typed at the caret of a text field, if any. */
function hintAt(target: EventTarget): Hint | undefined {
  const field = target as Field;
  if (field.tagName !== 'TEXTAREA' && !['text', 'password'].includes(field.type)) return;
  // A variable's own value is sent as it is written.
  if (field.closest('[data-literal]')) return;
  const caret = field.selectionStart ?? 0;
  const fragment = /\{\{([^{}\n]*)$/.exec(field.value.slice(0, caret));
  if (!fragment || field.readOnly || caret !== field.selectionEnd) return;
  // Whatever the caret is inside of is replaced whole.
  const rest = /^[^{}\s/?&#]*\}\}/.exec(field.value.slice(caret))?.[0] ?? '';
  return {
    field,
    start: fragment.index,
    end: caret + rest.length,
    typed: (fragment[1] ?? '').trimStart().toLowerCase(),
    anchor: anchorOf(field, caret),
  };
}

/** Lists the variables in any text field inside it, dialogs included, once `{{` is typed there. */
export function VariableFields({
  variables,
  children,
  ...props
}: { variables: ApiPair[] } & ComponentProps<'div'>) {
  const id = useId();
  const [hint, setHint] = useState<Hint>();
  const [index, setIndex] = useState(0);
  const known = effectiveVariables(variables);
  const matches = hint ? [...known.keys()].filter((k) => k.toLowerCase().includes(hint.typed)) : [];
  const field = hint?.field;
  // Text of several lines can hold braces of its own.
  const open = !!field && (matches.length > 0 || field.tagName !== 'TEXTAREA');
  const selected = index < matches.length ? index : 0;
  const option = open && matches.length ? id + selected : undefined;

  useEffect(() => {
    if (!field || !open) return;
    const next = {
      ...(field.tagName === 'INPUT' && { role: 'combobox', 'aria-expanded': 'true' }),
      'aria-autocomplete': 'list',
      'aria-controls': id,
      ...(option && { 'aria-activedescendant': option }),
    };
    const old = Object.keys(next).map((name) => [name, field.getAttribute(name)] as const);
    for (const [name, value] of Object.entries(next)) field.setAttribute(name, value);
    if (option) field.ownerDocument.getElementById(option)?.scrollIntoView?.({ block: 'nearest' });
    return () => {
      for (const [name, value] of old)
        if (value === null) field.removeAttribute(name);
        else field.setAttribute(name, value);
    };
  }, [field, open, option, id]);

  const locate = (target: EventTarget) => {
    setHint(hintAt(target));
    setIndex(0);
  };
  function insert(key?: string) {
    if (!hint || !key) return;
    const { field, start, end } = hint;
    const name = `{{${key}}}`;
    // As typed by a person: React hears a change only past its own setter.
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), 'value')?.set?.call(
      field,
      field.value.slice(0, start) + name + field.value.slice(end),
    );
    field.setSelectionRange(start + name.length, start + name.length);
    field.dispatchEvent(new Event('input', { bubbles: true }));
    setHint(undefined);
  }
  return (
    <Variables value={variables}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: It listens to the fields inside it. */}
      <div
        {...props}
        onChange={(event) => locate(event.target)}
        onSelect={(event) => locate(event.target)}
        onBlur={() => setHint(undefined)}
        onKeyDownCapture={(event) => {
          if (!open || event.target !== field || event.nativeEvent.isComposing) return;
          if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
          const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
          if (event.key === 'Escape') setHint(undefined);
          else if (step && matches.length)
            setIndex((selected + step + matches.length) % matches.length);
          else if (event.key === 'Enter' || (event.key === 'Tab' && matches.length))
            insert(matches[selected]);
          else return;
          event.preventDefault();
          event.stopPropagation();
        }}
      >
        {children}
        <Popover open={open}>
          {hint && <PopoverAnchor virtualRef={{ current: hint.anchor }} />}
          <PopoverContent
            id={id}
            role="listbox"
            aria-label="Variables"
            align="start"
            className="max-h-56 w-80 overflow-auto p-1.5"
            onOpenAutoFocus={(event) => event.preventDefault()}
            onCloseAutoFocus={(event) => event.preventDefault()}
            // The field keeps the focus, and its own keys and blur close the list.
            onInteractOutside={(event) => event.preventDefault()}
            onEscapeKeyDown={(event) => event.preventDefault()}
          >
            {!matches.length && (
              <div
                role="option"
                tabIndex={-1}
                aria-selected={false}
                aria-disabled
                className="p-2 text-muted-foreground text-xs"
              >
                {known.size ? 'Unknown variable' : 'No variables yet. Add one in the collection.'}
              </div>
            )}
            {matches.map((key, i) => (
              <MenuRow
                id={id + i}
                key={key}
                role="option"
                aria-selected={i === selected}
                tabIndex={-1}
                className="gap-3 aria-selected:bg-picked"
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => insert(key)}
              >
                <span className="max-w-[60%] shrink-0 truncate font-mono text-state-working">
                  {key}
                </span>
                <span className="ml-auto min-w-0 truncate text-muted-foreground text-xs">
                  {preview(known.get(key)?.row.value)}
                </span>
              </MenuRow>
            ))}
          </PopoverContent>
        </Popover>
      </div>
    </Variables>
  );
}

/** Only an address is shown, without its path: any other value may be a credential. */
function preview(value = '') {
  if (!value.trim()) return 'No value';
  const { protocol, host } = URL.canParse(value) ? new URL(value) : {};
  return protocol && host ? `${protocol}//${host}` : '••••••••';
}
