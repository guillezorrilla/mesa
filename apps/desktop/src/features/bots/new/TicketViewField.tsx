import { GENERAL_PROJECT } from '@mesa/core/browser';
import { PickerField } from '@/components/controls/PickerField';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { Label } from '@/components/ui/label';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import type { NewBot } from './useNewBot';

/** Saved views belong to the profile. A shared view appears once, whoever follows it. */
export function TicketViewField({ bot }: { bot: NewBot }) {
  const { data, error, refresh } = bot.views;
  const saved = (data ?? []).map(({ name, provider, describe }) => ({
    name,
    value: name,
    detail: describe,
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
        disabled={!saved.length}
        shown={
          selected ??
          (general || bot.view || !followed?.length ? { name: 'Choose a saved view' } : all)
        }
        groups={[
          { heading: 'Saved views', items: saved },
          { items: general || !followed?.length ? [] : [all] },
        ]}
        onPick={(view) => bot.edit({ view })}
      />
      {error ? (
        <RetryAlert title="Could not read saved views" message={error.message} onRetry={refresh} />
      ) : (
        <Muted size="xs" className="[overflow-wrap:anywhere]">
          {!data
            ? 'Reading saved views...'
            : !saved.length
              ? 'Create a saved view in Tasks to watch tickets.'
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
