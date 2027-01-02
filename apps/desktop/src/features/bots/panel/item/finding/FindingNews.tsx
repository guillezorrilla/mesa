import type { BotItem } from '@mesa/core';
import { waitReason } from '@mesa/core/browser';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { useNow } from '@/lib/time/useNow';
import { useNavigate } from '@/lib/window/useNavigate';
import { linkName } from '../../../activity/entryWords';
import { useOpenItem } from '../../../activity/openItem';
import { nextAt, stamp } from '../../../when';

const LINK =
  'font-medium text-foreground hover:underline focus-visible:outline-2 focus-visible:outline-ring';

/** What an item waits for, and what changed since a finding was reported: how it ended, that it came
 * back, and its fix. */
export function FindingNews({ item }: { item: BotItem }) {
  const now = useNow();
  const navigate = useNavigate();
  const openItem = useOpenItem();
  const { fix, cameBack, confirmed, unconfirmed, snoozedUntil, duplicateOf, waiting } = item;
  if (item.group === 'closed')
    return item.reason || duplicateOf ? (
      <div className="space-y-1.5 leading-relaxed">
        {duplicateOf && (
          <p>
            It repeats{' '}
            <button type="button" className={LINK} onClick={() => openItem?.(String(duplicateOf))}>
              #{duplicateOf}
            </button>
            , which has its links and fixes.
          </p>
        )}
        {item.reason && <p className="whitespace-pre-wrap break-words">{item.reason}</p>}
      </div>
    ) : null;
  if (!fix && !cameBack && !confirmed && !unconfirmed && !snoozedUntil && !waiting) return null;
  return (
    <div className="space-y-1.5 leading-relaxed">
      {waiting && (
        <p className="break-words">
          {waitReason(waiting, now)}. Then: {waiting.note}
        </p>
      )}
      {cameBack && (
        <p className="break-words">
          Came back {stamp(cameBack.at, now)}: {cameBack.text}
        </p>
      )}
      {confirmed && (
        <p className="break-words">
          Last confirmed {stamp(confirmed.at, now)}: {confirmed.text}
        </p>
      )}
      {unconfirmed && <p>The last {unconfirmed} checks did not see it. It may be gone.</p>}
      {snoozedUntil && <p>Snoozed until {nextAt(snoozedUntil, now)}.</p>}
      {fix?.state === 'started' && (
        <p>
          <button
            type="button"
            className={LINK}
            onClick={() => navigate?.({ kind: 'session', id: fix.session })}
          >
            A session
          </button>{' '}
          is fixing it. Its pull request shows here once it is open.
        </p>
      )}
      {(fix?.state === 'open' || fix?.state === 'merged') && (
        <p>
          <ExternalLink href={fix.url} className={LINK}>
            {linkName(fix.url)}
          </ExternalLink>{' '}
          {fix.state === 'open'
            ? 'fixes it and is not merged yet.'
            : 'is merged. The finding closes when a check that includes it passes.'}
        </p>
      )}
    </div>
  );
}
