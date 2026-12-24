import type { CheckedRun, PrChecks } from '@mesa/core';
import { duration } from '@mesa/core/browser';
import {
  ChevronDown,
  ChevronRight,
  CircleCheck,
  CircleDashed,
  CircleSlash,
  CircleX,
  ExternalLink as ExternalIcon,
  type LucideIcon,
} from 'lucide-react';
import { useId, useState } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { cn } from '@/lib/utils';
import { CheckLog } from './CheckLog';
import { LINK_ICON } from './ChecksHead';
import { FORGE } from './forge';
import type { SendToAgent } from './useSendToAgent';

const STATE: Record<CheckedRun['state'], { icon: LucideIcon; tone: string; word: string }> = {
  failing: { icon: CircleX, tone: 'text-state-failed', word: 'failed' },
  pending: { icon: CircleDashed, tone: 'text-state-waiting', word: 'running' },
  passing: { icon: CircleCheck, tone: 'text-state-idle', word: 'passed' },
  skipped: { icon: CircleSlash, tone: 'text-muted-foreground', word: 'skipped' },
};

/**
 * One check: its state, name and time, and its page. It opens on its log, or on its steps when it
 * is a pipeline, each a row of its own; a failing pipeline starts open.
 */
export function CheckRow(props: {
  check: CheckedRun;
  project: string;
  provider: PrChecks['provider'];
  agent: SendToAgent;
}) {
  const { check, project, provider, agent } = props;
  const { icon: Icon, tone, word } = STATE[check.state];
  const steps = check.steps ?? [];
  const [chosen, setOpen] = useState<boolean>();
  const open = chosen ?? (check.state === 'failing' && steps.length > 0);
  const id = useId();
  const opens = steps.length > 0 || check.log !== undefined;
  const Chevron = open ? ChevronDown : ChevronRight;
  const label = (
    <>
      <Icon aria-label={word} role="img" className={cn('size-4 shrink-0', tone)} />
      <span className="min-w-0 flex-1 break-words text-left">{check.name}</span>
      <span className="shrink-0 text-muted-foreground text-xs tabular-nums">
        {check.seconds === undefined
          ? check.state !== 'passing' && check.state !== 'failing' && word
          : duration(check.seconds)}
      </span>
    </>
  );
  return (
    <li data-check={check.name} data-state={check.state}>
      <div className="flex items-center pr-1.5 pl-3">
        {opens ? (
          <button
            type="button"
            aria-expanded={open}
            aria-controls={id}
            className="flex min-h-8 min-w-0 flex-1 items-center gap-2 rounded-md text-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
            onClick={() => setOpen(!open)}
          >
            {label}
            <Chevron aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          </button>
        ) : (
          <div className="flex min-h-8 min-w-0 flex-1 items-center gap-2 text-sm">{label}</div>
        )}
        {check.url ? (
          <ExternalLink href={check.url} className={LINK_ICON}>
            <ExternalIcon
              aria-label={`Open ${check.name} on ${check.log || steps.length ? FORGE[provider].name : 'its page'}`}
              className="size-4"
            />
          </ExternalLink>
        ) : (
          <span className="size-8 shrink-0" />
        )}
      </div>
      {open && (
        <div id={id}>
          {check.log && (
            <CheckLog
              project={project}
              log={check.log}
              failing={check.state === 'failing'}
              agent={agent}
            />
          )}
          {steps.length > 0 && (
            <ul aria-label={`Steps of ${check.name}`} className="ml-5 border-l">
              {steps.map((step, index) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: a pipeline's steps keep their order.
                <CheckRow key={index} {...props} check={step} />
              ))}
            </ul>
          )}
        </div>
      )}
    </li>
  );
}
