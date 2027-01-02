import type { ItemGroup } from '@mesa/core';
import { useEffect, useRef } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import { ItemRow } from '../home/ItemRow';
import type { BotWork } from '../useBotWork';
import { CloseAskingDialog } from './CloseAskingDialog';
import { PickBar } from './PickBar';
import { usePickItems } from './usePickItems';

/** Home's open items to select from, in its groups, and what is done to those selected at its foot. */
export function PickItemsPanel(props: {
  work: BotWork;
  only: readonly ItemGroup[];
  onLeave: () => void;
}) {
  const pick = usePickItems(props.work, props.only);
  const { groups, chosen, failed, acting } = pick;
  const panel = useRef<HTMLElement>(null);
  // The button that opened it is gone, and one that is off during a change lets go of the keyboard:
  // Escape leaves from here.
  useEffect(() => {
    if (!acting && document.activeElement === document.body) panel.current?.focus();
  }, [acting]);
  return (
    <section
      ref={panel}
      aria-label="Select items"
      tabIndex={-1}
      className="flex min-h-full flex-col outline-none"
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || event.defaultPrevented) return;
        event.stopPropagation();
        props.onLeave();
      }}
    >
      <div className="flex-1 space-y-4 px-4 pt-3 pb-4">
        {!groups.length && <Muted>No open items to select.</Muted>}
        {groups.map(({ name, items }) => {
          const ids = items.map(({ id }) => id);
          const on = chosen.filter(({ id }) => ids.includes(id)).length;
          return (
            <section key={name} aria-label={name}>
              {/* biome-ignore lint/a11y/noLabelWithoutControl: the checkbox is the control */}
              <label className="flex w-fit items-center gap-3 py-1 font-medium text-[13px] text-muted-foreground hover:text-foreground">
                <Checkbox
                  aria-label={`All in ${name}`}
                  disabled={acting}
                  checked={on === ids.length || (on > 0 && 'indeterminate')}
                  onCheckedChange={(all) => pick.set(ids, all === true)}
                />
                {name}
                <span className="font-normal text-xs tabular-nums">{ids.length}</span>
              </label>
              <ul className="mt-1">
                {items.map((item) => (
                  <ItemRow
                    key={item.id}
                    item={item}
                    pick={{
                      on: chosen.includes(item),
                      set: (next) => pick.set([item.id], next),
                      disabled: acting,
                    }}
                  />
                ))}
              </ul>
            </section>
          );
        })}
      </div>
      <footer className="sticky bottom-0 space-y-2 border-t bg-panel px-4 py-3">
        {failed.length > 0 && (
          <>
            <ErrorLine>
              {failed.length === 1
                ? '1 item did not change'
                : `${failed.length} items did not change`}
            </ErrorLine>
            <ul
              aria-label="Did not change"
              className="max-h-32 space-y-1 overflow-y-auto pl-6 text-xs"
            >
              {failed.map(({ item, why }) => (
                <li key={item.id} className="break-words">
                  {/* Most reasons name the item by its number already. */}
                  {!why.startsWith(`#${item.number} `) && `#${item.number} `}
                  {why}
                </li>
              ))}
            </ul>
          </>
        )}
        <PickBar pick={pick} onLeave={props.onLeave} />
      </footer>
      {pick.closing && (
        <CloseAskingDialog
          asking={pick.asking}
          others={chosen.length - pick.asking.length}
          onAll={pick.closeAll}
          onOthers={pick.closeOthers}
          onCancel={pick.keepOpen}
        />
      )}
    </section>
  );
}
