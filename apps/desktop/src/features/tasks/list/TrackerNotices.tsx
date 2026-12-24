import type { ProviderId, SourceRow, TrackerTickets } from '@mesa/core';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { ConnectButton } from '@/features/sources/ConnectButton';
import { GithubRepoGate } from '@/features/tickets/github/GithubRepoGate';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { TRACKERS } from '@/features/tickets/tracker/trackers';

/** One line about a tracker, with what to do about it. */
function Notice(props: {
  tracker: ProviderId;
  alert?: boolean;
  text?: string;
  children?: ReactNode;
}) {
  const { short } = TRACKERS[props.tracker];
  return (
    <div
      role={props.alert ? 'alert' : 'status'}
      data-testid="tracker-notice"
      className="flex min-h-11 items-center gap-3 border-t px-5 py-1.5 text-[13px]"
    >
      <TrackerIcon tracker={props.tracker} className="shrink-0" />
      {props.text && (
        <span className="min-w-0 flex-1 break-words">
          {!props.text.startsWith(short) && <span className="font-medium">{short} </span>}
          <span className="text-muted-foreground">{props.text}</span>
        </span>
      )}
      {props.children}
    </div>
  );
}

/** Whether `entry`'s tracker was never signed in to, which is no failure. */
export const neverConnected = (entry: TrackerTickets, sources: readonly SourceRow[] | undefined) =>
  entry.connect !== undefined &&
  sources?.find((source) => source.id === entry.connect)?.connected === false;

/**
 * What the trackers say beside their tickets: a failure with Reconnect or Try again, a view's note,
 * GitHub reading no repo yet, and Connect for the trackers not signed in to: `only` that one's when
 * Tasks shows one tracker, all of them when none is connected, else none.
 */
export function TrackerNotices(props: {
  trackers: readonly TrackerTickets[];
  sources: readonly SourceRow[] | undefined;
  only: ProviderId | undefined;
  /** GitHub is connected and Mesa's app reads no repo. */
  noRepos: boolean;
  reading: readonly ProviderId[];
  onRetry: (entry: TrackerTickets) => void;
  onConnected: () => void;
}) {
  const { sources, only } = props;
  const none = props.trackers.every((entry) => neverConnected(entry, sources));
  return (
    <>
      {props.trackers.map((entry) => {
        const { tracker, error, connect, note } = entry;
        const never = neverConnected(entry, sources);
        // Whether it was ever signed in to is not known yet.
        if (never ? !(none || only) : connect && !sources) return null;
        if (!error) return note ? <Notice key={tracker} tracker={tracker} text={note} /> : null;
        return (
          <Notice
            key={tracker}
            tracker={tracker}
            alert={!never}
            text={never ? TRACKERS[tracker].signIn : error}
          >
            {connect ? (
              <ConnectButton
                source={{ id: connect, connected: !never }}
                variant="outline"
                onDone={props.onConnected}
              />
            ) : (
              <Button
                variant="outline"
                size="sm"
                disabled={props.reading.includes(tracker)}
                onClick={() => props.onRetry(entry)}
              >
                Try again
              </Button>
            )}
          </Notice>
        );
      })}
      {props.noRepos && (
        <Notice tracker="github">
          <GithubRepoGate>
            <span className="flex-1">Mesa can read your repos now.</span>
            <Button variant="outline" size="sm" onClick={props.onConnected}>
              Show their issues
            </Button>
          </GithubRepoGate>
        </Notice>
      )}
    </>
  );
}
