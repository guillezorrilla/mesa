import type { BotReport } from '@mesa/core';
import { shortAgo } from '@mesa/core/browser';
import { CappedList } from '@/components/CappedList';
import { SectionLabel } from '@/components/SectionLabel';
import { useNavigate } from '@/lib/useNavigate';

/** The bot's latest reports, each opening its note in the vault. */
export function GoalReports({ reports }: { reports: readonly BotReport[] }) {
  const navigate = useNavigate();
  if (!reports.length) return null;
  return (
    <section aria-label="Reports" className="border-t pt-3">
      <SectionLabel>Reports</SectionLabel>
      <CappedList
        items={reports}
        cap={3}
        noun="reports"
        className="mt-1"
        render={({ path, title, created }) => (
          <li key={path}>
            <button
              type="button"
              className="-mx-1.5 flex w-[calc(100%+0.75rem)] items-baseline gap-2 rounded-md px-1.5 py-1.5 text-left text-sm hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
              onClick={() => navigate?.({ kind: 'vault', path })}
            >
              <span className="min-w-0 flex-1 truncate">{title ?? path.split('/').at(-1)}</span>
              {created && (
                <time
                  dateTime={created}
                  className="shrink-0 text-muted-foreground text-xs tabular-nums"
                >
                  {shortAgo(created, Date.now())}
                </time>
              )}
            </button>
          </li>
        )}
      />
    </section>
  );
}
