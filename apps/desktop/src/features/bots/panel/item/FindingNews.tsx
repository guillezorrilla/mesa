import type { BotItem } from '@mesa/core';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { useNow } from '@/lib/time/useNow';
import { useNavigate } from '@/lib/window/useNavigate';
import { linkName } from '../../activity/entryWords';
import { stamp } from '../../when';

const LINK =
  'font-medium text-foreground hover:underline focus-visible:outline-2 focus-visible:outline-ring';

/** What changed since a finding was reported: how it ended, that it came back, and its fix. */
export function FindingNews({ item }: { item: BotItem }) {
  const now = useNow();
  const navigate = useNavigate();
  const { fix, cameBack } = item;
  if (item.group === 'closed')
    return item.reason ? (
      <p className="whitespace-pre-wrap break-words leading-relaxed">{item.reason}</p>
    ) : null;
  if (!fix && !cameBack) return null;
  return (
    <div className="space-y-1.5 leading-relaxed">
      {cameBack && (
        <p className="break-words">
          Came back {stamp(cameBack.at, now)}: {cameBack.text}
        </p>
      )}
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
