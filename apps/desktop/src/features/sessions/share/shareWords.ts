import type { Config, ProjectRow, SessionRow, ShareAudience, ShareRow } from '@mesa/core';
import { counted, formatBytes } from '@mesa/core/browser';
import { type Company, companyOf, type Decided } from '@/features/organization/company';
import type { CommandError } from '@/lib/calls/useCommand';

export type SharingRules = Pick<Config, 'sharing'> & Decided;

/** Why a session of `row` cannot be shared, when its profile or one of its projects says so. */
export function sharingOff(
  row: SessionRow,
  config: SharingRules | undefined,
  projects: readonly ProjectRow[] | undefined,
): string | undefined {
  const company = companyOf(config);
  const off = config?.sharing?.enabled === false;
  if (off && company?.sets('sharing.enabled')) return `Turned off by ${company.name}`;
  if (off) return 'Sharing is off in Settings > Sharing';
  const names = [row.project, ...((row.managed && row.additional) || []).map((a) => a.project)];
  const project = projects?.find((p) => names.includes(p.name) && p.overrides.sharing === false);
  return project && `Sharing is off for ${project.label}`;
}

/** Whether this Mac can make a share for the people of its `company` alone. */
export const hasCompanyKey = (company: Company | undefined) =>
  Number(company?.value('sharing.companyKeys') ?? 0) > 0;

/** Whether `company` allows no other share. */
export const companyOnly = (company: Company | undefined) =>
  company?.value('sharing.audience') === 'company';

/** Who can read a share, as a sentence begins. */
export const readers = (audience: ShareAudience, company: Company | undefined) =>
  audience === 'company' ? `People at ${company?.name ?? 'your company'}` : 'Anyone with the link';

/** Said beside the link of a share that the page in a browser cannot open; none for the others. */
export const notInBrowser = (share: Pick<ShareRow, 'ownServer' | 'audience'>) =>
  share.ownServer || share.audience === 'company'
    ? 'The link opens in Mesa, not in a browser.'
    : undefined;

export const day = (at: string) =>
  new Date(at).toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });

/** How long until `at`: "in 6 days", or its hour on the last day. */
export function until(at: string, now: number): string {
  const left = (Date.parse(at) - now) / 86_400_000;
  if (left >= 1) return `in ${counted(Math.round(left), 'day')}`;
  return `at ${hour(at)}`;
}

const hour = (at: string) =>
  new Date(at).toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });

/** How many of a session's newest turns a person can choose to share. */
export const LAST_TURNS = [1, 2, 3, 5, 10, 20, 50];

/** Why the CLI refused, as its details name it. */
export const reasonOf = (error: CommandError | undefined) =>
  (error?.details as { reason?: string } | undefined)?.reason;

/** A share's refusal as the app says it: the CLI's own words name its flags. */
export function shareError(error: CommandError): string {
  const { reason, resetsAt, bytes, maxBytes } = (error.details ?? {}) as Record<string, unknown>;
  const again =
    typeof resetsAt === 'string' ? `Try again after ${hour(resetsAt)}` : 'Try again later';
  switch (reason) {
    case 'not_agreed':
    case 'crew_changed':
      return 'The crew changed. Review the updated list before sharing.';
    case 'too_large':
      return `${
        typeof bytes === 'number' && typeof maxBytes === 'number'
          ? `This share is ${formatBytes(bytes)}, and the most a share may have is ${formatBytes(maxBytes)}.`
          : 'This share is too big for the store.'
      } Leave the diff out or share fewer turns.`;
    case 'daily_limit':
      return `Today's shares to Mesa's store are used up. ${again}, or use your own bucket.`;
    case 'store_full':
      return `Mesa's store is full. ${again}, or use your own bucket.`;
    case 'rate_limited':
      return 'Too many requests to the store. Try again in a minute.';
    case 'unreachable':
      return 'The store cannot be reached. Check the network and try again.';
    case 'sharing_off':
      return "Mesa's store takes no shares for now. Try again later, or use your own bucket.";
    case 'not_open':
      return "Mesa's store is not open yet. You can share to your own bucket.";
    default:
      return error.message;
  }
}
