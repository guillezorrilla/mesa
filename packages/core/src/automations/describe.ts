import { AGENT_LABELS } from '../agents/names.js';
import { monitorSources } from './monitor.js';
import type { AutomationRule } from './schema.js';

const DAYS = ['Sundays', 'Mondays', 'Tuesdays', 'Wednesdays', 'Thursdays', 'Fridays', 'Saturdays'];
const WEEKDAYS: Record<string, string> = { '*': 'Every day', '1-5': 'Weekdays', '0,6': 'Weekends' };
const two = (n: string) => n.padStart(2, '0');

/** A time of the day as the rest of Mesa says it: 9:00 AM (rust/mesa-core/src/profile/fresh.rs too). */
export const dayTime = (hour: string, minute: string) =>
  `${Number(hour) % 12 || 12}:${two(minute)} ${Number(hour) % 24 < 12 ? 'AM' : 'PM'}`;

/**
 * A cron schedule in words for its common shapes: every minute or N minutes, hourly or every N
 * hours, or a daily time on every day, weekdays, weekends or one weekday.
 * ponytail: any other shape reads as its expression; add a shape when rules use it.
 */
export function cronWords(expression: string): string {
  const [minute = '', hour = '', day, month, weekday = ''] = expression.trim().split(/\s+/);
  const number = /^\d+$/;
  if (day === '1' && month === '*' && weekday === '*' && number.test(hour) && number.test(minute))
    return `On the first of every month at ${dayTime(hour, minute)}`;
  if (day === '*' && month === '*') {
    if ((weekday === '1-5' || weekday === '0,6') && (hour === '*' || hour.startsWith('*/'))) {
      const interval = cronWords(`${minute} ${hour} * * *`);
      if (!interval.startsWith('On cron'))
        return `${interval} on ${WEEKDAYS[weekday]?.toLowerCase()}`;
    }
    if (hour === '*' && weekday === '*') {
      if (minute === '*') return 'Every minute';
      if (/^\*\/\d+$/.test(minute)) return `Every ${minute.slice(2)} minutes`;
      if (number.test(minute)) return `Every hour at :${two(minute)}`;
    }
    if (minute === '0' && weekday === '*' && /^\*\/\d+$/.test(hour))
      return `Every ${hour.slice(2)} hours`;
    const days =
      WEEKDAYS[weekday] ?? (number.test(weekday) ? DAYS[Number(weekday) % 7] : undefined);
    if (days && number.test(minute) && number.test(hour))
      return `${days} at ${dayTime(hour, minute)}`;
  }
  return `On cron ${expression}`;
}

/** A pull request event in a project, in words. */
function prWords(event: AutomationRule['pr'], project: string) {
  if (event === 'opened') return `When a pull request opens in ${project}`;
  if (event === 'check-failed') return `When a check fails on a pull request in ${project}`;
  if (event === 'checks-passed') return `When the checks of a pull request in ${project} pass`;
  if (event === 'review-asked') return `When a pull request in ${project} asks for your review`;
  if (event === 'review') return `When a pull request in ${project} gets a review`;
  if (event === 'conflicted') return `When a pull request in ${project} gets conflicts`;
  if (event === 'merged') return `When a pull request merges in ${project}`;
  if (event === 'released') return `When ${project} has a new release or tag`;
  return `When a pull request in ${project} gets a comment`;
}

/** The pull requests a rule is limited to, in words. */
function limitWords({ author, label, into }: AutomationRule) {
  const limits = [author && `by ${author}`, label && `labelled ${label}`, into && `into ${into}`];
  const said = limits.filter(Boolean).join(', ');
  return said && ` (${said})`;
}

/** The later looks of a rule, in words. */
function againWords(hours = '') {
  if (!hours) return '';
  const all = hours.split(',');
  const last = all.pop();
  const said = all.length ? `${all.join(', ')} and ${last}` : last;
  return `, and again ${said} ${hours === '1' ? 'hour' : 'hours'} later`;
}

/** A new ticket in a project's followed views, or in one of them, in words. */
function ticketWords({ view, project, savedView, changes }: AutomationRule) {
  if (changes) return `${cronWords(changes)} if tickets changed`;
  if (savedView) return `When a new ticket appears in ${savedView}`;
  return `When a new ticket appears in ${project}'s ${view ? `${view} view` : 'followed views'}`;
}

function monitorWords(monitor: NonNullable<AutomationRule['monitor']>) {
  const sources = monitorSources(monitor)
    .map((row) =>
      [row.source, row.scope, row.channel && `in Slack ${row.channel}`].filter(Boolean).join(' '),
    )
    .join(', ');
  const response = {
    report: 'report changes',
    investigate: 'investigate',
    ticket: 'file a ticket',
    pr: 'propose a draft PR',
  };
  return `check ${sources} and ${response[monitor.response]}`;
}

/** A rule as one sentence: when it fires, what it does, and whether it asks first. */
export function describeAutomation(rule: AutomationRule): string {
  const when =
    rule.when === 'cron'
      ? cronWords(rule.cron ?? '')
      : rule.when === 'file'
        ? `When ${rule.file} changes`
        : rule.when === 'pr'
          ? prWords(rule.pr, rule.project) + limitWords(rule) + againWords(rule.again)
          : rule.when === 'ticket'
            ? ticketWords(rule)
            : rule.when === 'asked'
              ? `When ${rule.bot} is asked on a ticket or a pull request in ${rule.project}`
              : rule.when === 'once'
                ? 'Once'
                : `When a session becomes ${rule.state}`;
  const action = rule.monitor
    ? `ask ${rule.bot} to ${monitorWords(rule.monitor)}`
    : {
        skill: `run skill ${rule.skill}`,
        send: `message session ${rule.session}`,
        open: 'open a session',
        refresh: 'refresh sources',
        ask: `ask ${rule.bot}`,
      }[rule.run];
  const agent = rule.agent ? ` with ${AGENT_LABELS[rule.agent]}` : '';
  const guardrail = rule.guardrail === 'ask' ? 'asks first' : 'runs without asking';
  return `${when}, ${action}${agent}, ${guardrail}`;
}
