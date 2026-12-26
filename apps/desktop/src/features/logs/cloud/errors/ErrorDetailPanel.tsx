import type { CloudDeploy, CloudErrorGroup, IncidentLink } from '@mesa/core';
import {
  consoleUrl,
  deploysOf,
  groupQuery,
  jsonObject,
  linkReason,
  plainTitle,
  sinceTime,
  splitMessage,
  startedAfter,
} from '@mesa/core/browser';
import { ExternalLink, Rocket, ScanSearch, Wrench } from 'lucide-react';
import { ExternalLink as Link } from '@/components/controls/ExternalLink';
import { CountPill } from '@/components/figures/CountPill';
import { Sparkline } from '@/components/figures/Sparkline';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Button } from '@/components/ui/button';
import { DropdownMenuItem } from '@/components/ui/dropdown-menu';
import type { CloudFilters } from '@/lib/client/projects/logs';
import { useNow } from '@/lib/time/useNow';
import { CopyButton } from '../../shared/CopyButton';
import { dayTime } from '../../shared/logLines';
import { ServiceDot } from '../../shared/ServiceDot';
import { DeployMarkers } from '../deploys/DeployMarkers';
import { MessagePanel } from '../entries/MessagePanel';
import { useCloudCopy } from '../entries/useCloudCopy';
import { fieldClause } from '../explorer/explorerQuery';
import { useCloudLogsConfig } from '../useCloudLogsConfig';
import { ErrorBadge } from './ErrorBadge';
import { ErrorOccurrencesPanel } from './ErrorOccurrencesPanel';
import { ErrorQuestionField } from './ErrorQuestionField';

function Section(props: { title: string; children: React.ReactNode }) {
  return (
    <section aria-label={props.title} className="grid gap-1.5">
      <SectionLabel>{props.title}</SectionLabel>
      {props.children}
    </section>
  );
}

/**
 * The Errors pane for one group (CONTEXT.md, Cloud Logs): its count over the range with the range's
 * deploys marked, the deploy it started soon after when there is one, its stack
 * folded, its top message variants, its context fields' facets, the groups linked to it and why,
 * its occurrences, and Ask about this, Fix in session, Copy (with its summary, query and link) and
 * Open in Cloud Console.
 */
export function ErrorDetailPanel(props: {
  group: CloudErrorGroup;
  related: { links: IncidentLink[]; other: CloudErrorGroup; key: string }[];
  filters: CloudFilters;
  /** The range's deploys (useDeploys). */
  deploys: readonly CloudDeploy[];
  onSelect: (key: string) => void;
  onAsked: () => void;
  onCarry: (conversation: string) => void;
  onFix: (group: CloudErrorGroup) => void;
  onExplore: (query: CloudFilters) => void;
}) {
  const { group } = props;
  const { copy, copySummary, copyText } = useCloudCopy();
  const { gcp } = useCloudLogsConfig();
  const query = groupQuery(group, gcp);
  const url = consoleUrl(group.project, query, { since: props.filters.since });
  const samples = group.samples ?? [];
  const raw = group.sample || samples[0]?.message || group.message;
  const json = jsonObject(splitMessage(raw).head);
  const afterDeploy = startedAfter(group, props.deploys);
  // The range the chart spans, as core counts it: `since` back from now.
  const now = useNow();
  const from = Date.parse(sinceTime(props.filters.since ?? '1h', new Date(now)));
  const occurrences = {
    env: props.filters.env,
    since: props.filters.since,
    all: props.filters.all,
    projects: [group.project],
    filter: query,
  };
  const explore = (extra?: string) =>
    props.onExplore({
      ...occurrences,
      filter: extra ? `${query} AND ${extra}` : query,
    });
  return (
    <article
      aria-label="Error detail"
      className="grid min-w-0 grid-cols-[minmax(0,1fr)] content-start gap-5 p-5"
    >
      <header className="grid gap-2">
        <h2 className="text-base font-semibold [overflow-wrap:anywhere]" title={group.message}>
          {plainTitle(group.message)}
        </h2>
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
          {group.badge && <ErrorBadge badge={group.badge} />}
          <CountPill
            count={group.count}
            className="rounded bg-state-failed/12 px-1.5 font-medium text-state-failed tabular-nums"
          />
          {group.services.map((service) => (
            <ServiceDot key={service} service={service} colorKey={`${group.project}/${service}`} />
          ))}
          <span>{group.project}</span>
          <span>First seen {dayTime(group.firstSeen, now) || 'unknown'}</span>
          <span>Last seen {dayTime(group.lastSeen, now) || 'unknown'}</span>
          {group.reported && (
            <span>
              {group.reported.count.toLocaleString()} across all environments (Error Reporting)
            </span>
          )}
          {afterDeploy && (
            <span className="inline-flex items-center gap-1 font-medium text-state-waiting">
              <Rocket aria-hidden className="size-3" /> {afterDeploy}
            </span>
          )}
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          <Button size="sm" className="h-7" onClick={() => explore()}>
            <ScanSearch aria-hidden /> View in Logs Explorer
          </Button>
          <Button size="sm" variant="outline" className="h-7" onClick={() => props.onFix(group)}>
            <Wrench aria-hidden /> Fix in session
          </Button>
          <CopyButton
            size="sm"
            label="Copy"
            onCopy={(format) => copy(samples.length ? samples : [], format)}
            extra={
              <>
                <DropdownMenuItem onSelect={() => copySummary(group, samples)}>
                  Copy summary
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => copyText(query, 'the query')}>
                  Copy query
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => copyText(url, 'the link')}>
                  Link to Cloud Console
                </DropdownMenuItem>
              </>
            }
          />
          <Link
            href={url}
            className="inline-flex h-7 items-center gap-1.5 rounded-md px-2.5 text-sm font-medium hover:bg-accent [&_svg]:size-4"
          >
            <ExternalLink aria-hidden /> Open in Cloud Console
          </Link>
        </div>
        <ErrorQuestionField
          key={JSON.stringify(occurrences)}
          filters={occurrences}
          group={group}
          onAsked={props.onAsked}
          onCarry={props.onCarry}
          onExplore={props.onExplore}
        />
      </header>
      {group.spark && (
        <Section title="Over the range">
          <div className="relative w-fit">
            <Sparkline
              counts={group.spark}
              className="h-12 gap-0.5 [&>span]:w-2"
              label={`${group.count} errors over the range`}
            />
            <DeployMarkers deploys={deploysOf(group, props.deploys)} from={from} to={now} />
          </div>
        </Section>
      )}
      <Section title={json ? 'Payload' : 'Stack'}>
        <div className="rounded-md border bg-muted/20 px-3 py-2 font-mono text-[11.5px] leading-5">
          <MessagePanel message={raw} open />
        </div>
      </Section>
      {(group.variants?.length ?? 0) > 1 && (
        <Section title="Message variants">
          <ol className="grid gap-1 font-mono text-[11.5px]">
            {group.variants?.map((variant) => (
              <li key={variant.message} className="flex gap-2">
                <span className="w-10 shrink-0 text-right text-muted-foreground tabular-nums">
                  {variant.count}
                </span>
                <span className="truncate" title={variant.message}>
                  {variant.message}
                </span>
              </li>
            ))}
          </ol>
        </Section>
      )}
      {(group.facets?.length ?? 0) > 0 && (
        <Section title="Context">
          <dl className="grid gap-1.5 text-xs">
            {group.facets?.map((facet) => (
              <div key={facet.key} className="flex flex-wrap items-baseline gap-1.5">
                <dt className="w-24 shrink-0 truncate text-muted-foreground">{facet.key}</dt>
                {facet.values.map(({ value, count }) => (
                  <dd key={value}>
                    <button
                      type="button"
                      title={`Open these with ${facet.key} = ${value} in Logs Explorer`}
                      className="rounded bg-muted px-1.5 font-mono text-[11px] hover:bg-accent"
                      onClick={() => explore(fieldClause(facet.key, value))}
                    >
                      {value} <span className="text-muted-foreground">{count}</span>
                    </button>
                  </dd>
                ))}
              </div>
            ))}
          </dl>
        </Section>
      )}
      {props.related.length > 0 && (
        <Section title="Related">
          <ul className="grid gap-1">
            {props.related.map(({ links, other, key }) => (
              <li key={key}>
                <button
                  type="button"
                  className="grid w-full grid-cols-[minmax(0,1fr)_auto] gap-x-3 gap-y-0.5 rounded px-2 py-1.5 text-left text-xs hover:bg-accent"
                  onClick={() => props.onSelect(key)}
                >
                  <span className="truncate font-mono">{plainTitle(other.message)}</span>
                  <span className="text-right text-muted-foreground tabular-nums">
                    {Math.round(Math.max(...links.map((l) => l.strength)) * 100)}%
                  </span>
                  <span className="col-span-2 text-muted-foreground">
                    {[...links]
                      .sort((a, b) => b.strength - a.strength)
                      .map(linkReason)
                      .join('; ')}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </Section>
      )}
      <Section title="Occurrences">
        <ErrorOccurrencesPanel group={group} filters={occurrences} />
      </Section>
    </article>
  );
}
