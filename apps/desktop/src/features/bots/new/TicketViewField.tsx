import type { ProviderId } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { ChevronRight, Plus } from 'lucide-react';
import { useState } from 'react';
import { PickerField } from '@/components/controls/PickerField';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Label } from '@/components/ui/label';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { TRACKER_IDS, TRACKERS } from '@/features/tickets/tracker/trackers';
import type { NewBot } from './useNewBot';

/** Saved views belong to the profile. A shared view appears once, whoever follows it. */
export function TicketViewField({ bot }: { bot: NewBot }) {
  const { data, error, refresh } = bot.views;
  const [open, setOpen] = useState(false);
  const [adding, setAdding] = useState<ProviderId>();
  const Follow = adding && TRACKERS[adding].Follow;
  const saved = (data ?? []).map(({ name, provider, describe }) => ({
    name,
    value: name,
    detail: describe,
    tag: TRACKERS[provider].name,
    search: `${name} ${provider} ${describe}`,
    icon: <TrackerIcon tracker={provider} className="size-4 shrink-0" />,
  }));
  const general = bot.project === GENERAL_PROJECT;
  const followed = bot.template?.needs.find((need) => need.need === 'tracker')?.views;
  const all = {
    name: `All views followed by ${bot.project}`,
    value: '',
  };
  const selected = saved.find((view) => view.name === bot.view);
  return (
    <div className="space-y-2">
      <Label htmlFor="new-bot-view">Ticket view</Label>
      <PickerField
        id="new-bot-view"
        label="Ticket view"
        framed
        placeholder="Search saved views"
        value={bot.view ?? ''}
        open={open}
        onOpenChange={setOpen}
        shown={
          selected ??
          (general || bot.view || !followed?.length ? { name: 'Choose a saved view' } : all)
        }
        groups={[
          { heading: 'Saved views', items: saved },
          { items: general || !followed?.length ? [] : [all] },
        ]}
        onPick={(view) => bot.edit({ view })}
        footer={
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                className="w-full justify-start rounded-none border-t px-3"
              >
                <Plus aria-hidden />
                New view
                <ChevronRight aria-hidden className="ml-auto size-4 text-muted-foreground" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" side="right">
              {TRACKER_IDS.map((id) => (
                <DropdownMenuItem
                  key={id}
                  onSelect={() => {
                    setOpen(false);
                    setAdding(id);
                  }}
                >
                  <TrackerIcon tracker={id} />
                  {TRACKERS[id].name}
                </DropdownMenuItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        }
      />
      {Follow && (
        <Follow
          onCancel={() => setAdding(undefined)}
          onFollowed={(view) => {
            setAdding(undefined);
            bot.edit({ view });
            void refresh();
          }}
        />
      )}
      {error ? (
        <RetryAlert title="Could not read saved views" message={error.message} onRetry={refresh} />
      ) : (
        <Muted size="xs" className="[overflow-wrap:anywhere]">
          {!data
            ? 'Reading saved views...'
            : !saved.length
              ? 'Choose New view to find tickets in your tracker.'
              : bot.view && !selected
                ? 'That view is no longer available. Choose another.'
                : !general && !bot.view && followed?.length
                  ? `Watching ${followed.join(', ')}. Choose one saved view to narrow the list.`
                  : 'A shared view is watched once, even if several projects follow it. You can chat in General.'}
        </Muted>
      )}
    </div>
  );
}
