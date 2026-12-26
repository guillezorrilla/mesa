import type { CloudDeploy, CloudErrorGroup } from '@mesa/core';
import { groupKey, plainTitle, startedAfter } from '@mesa/core/browser';
import { Rocket } from 'lucide-react';
import { Sparkline } from '@/components/figures/Sparkline';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { dayTime } from '../../shared/logLines';
import { ServiceDot } from '../../shared/ServiceDot';
import { ErrorBadge } from './ErrorBadge';
import { ERROR_ROW } from './errorRow';

/**
 * An error group in the Errors list, one minimum height: its title without ids and numbers over its
 * service, badge, the deploy it started soon after and first and last seen; its count and a sparkline of the range in one right-hand column.
 */
export function CloudErrorGroupRow(props: {
  group: CloudErrorGroup;
  selected: boolean;
  nested?: boolean;
  /** The range's deploys, for the one it started soon after (startedAfter). */
  deploys: readonly CloudDeploy[];
  onSelect: () => void;
}) {
  const now = useNow();
  const { group } = props;
  const afterDeploy = startedAfter(group, props.deploys);
  return (
    <button
      type="button"
      aria-pressed={props.selected}
      data-group={groupKey(group)}
      className={cn(
        ERROR_ROW,
        'w-full border-l-2 border-transparent text-left hover:bg-accent/50 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring',
        props.nested && 'pl-6',
        props.selected &&
          'border-l-state-working bg-state-working/[0.08] hover:bg-state-working/10',
      )}
      onClick={props.onSelect}
    >
      <span className="grid min-w-0 gap-1">
        <span
          className="truncate font-mono text-[12px] font-medium text-foreground"
          title={group.message}
        >
          {plainTitle(group.message)}
        </span>
        <span className="flex min-w-0 items-center gap-2 text-[11px] text-muted-foreground">
          {group.services.length ? (
            <ServiceDot
              service={group.services[0] as string}
              colorKey={`${group.project}/${group.services[0]}`}
            />
          ) : (
            <span>no service</span>
          )}
          {group.services.length > 1 && <span>+{group.services.length - 1}</span>}
          {group.badge && <ErrorBadge badge={group.badge} />}
          {afterDeploy && (
            <span role="img" aria-label={afterDeploy} title={afterDeploy}>
              <Rocket aria-hidden className="size-3 text-state-waiting" />
            </span>
          )}
        </span>
        <span className="flex flex-wrap gap-x-3 text-[11px] text-muted-foreground tabular-nums">
          <span>First seen {dayTime(group.firstSeen, now) || 'unknown'}</span>
          <span>Last seen {dayTime(group.lastSeen, now) || 'unknown'}</span>
        </span>
      </span>
      <span className="grid justify-items-end gap-1">
        <span className="font-mono text-[12px] font-semibold text-state-failed tabular-nums">
          {group.count.toLocaleString()}{' '}
          <span className="font-sans text-[11px] font-normal text-muted-foreground">
            {group.count === 1 ? 'event' : 'events'}
          </span>
        </span>
        {group.spark ? (
          <Sparkline
            counts={group.spark}
            className="h-3.5"
            label={`${group.count} over the range`}
          />
        ) : (
          <span className="h-3.5" />
        )}
      </span>
    </button>
  );
}
