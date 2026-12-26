import type { JoinedLibrary } from '@mesa/core';
import { TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { Notice } from '@/components/status/Notice';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { PlaceText } from '@/lib/place/PlaceText';

function Warning(props: { testId: string; title: string; children: ReactNode }) {
  return (
    <Alert className="[&>svg]:text-state-waiting" data-testid={props.testId}>
      <TriangleAlert aria-hidden />
      <AlertTitle>
        <PlaceText>{props.title}</PlaceText>
      </AlertTitle>
      <AlertDescription>{props.children}</AlertDescription>
    </Alert>
  );
}

/**
 * What is wrong with the library for as long as it is so: a version this Mac refused though the host
 * shows it as merged, no approval asked for, or a repository out of reach.
 */
export function LibraryAlerts({ library }: { library: JoinedLibrary }) {
  const { refused, problem, version } = library;
  return (
    <>
      {library.missing && <Notice tone="warning" title={library.missing} />}
      {library.waiting && (
        <Warning testId="library-waiting" title="This profile is not in your company's library yet">
          <p className="break-words">{library.waiting}</p>
        </Warning>
      )}
      {refused.length > 0 && (
        <Warning testId="library-refused" title="The newest change is not in use on this Mac">
          {refused.map((one) => (
            <p key={`${one.kind}-${one.number}`} className="break-words">
              {one.why}
            </p>
          ))}
          <p>
            {library.way === 'pull-requests' && `${library.host} shows it as merged. `}
            <PlaceText>This Mac keeps version {version.number} until it is mended there.</PlaceText>
          </p>
        </Warning>
      )}
      {library.asksApproval === false && (
        <Warning
          testId="library-no-approval"
          title={`${library.host} does not ask for an approval`}
        >
          <p>
            One person alone can change a skill on every Mac.{' '}
            {library.started
              ? library.approvalRule
              : `Whoever set up the library can change that on ${library.host}.`}
          </p>
          {library.started && library.rulesPage && (
            <ExternalLink href={library.rulesPage}>
              Open the settings on {library.host}
            </ExternalLink>
          )}
        </Warning>
      )}
      {problem && (
        <Warning testId="library-problem" title="The library could not be read">
          <p className="break-words">{problem}</p>
          <p>
            <PlaceText>This Mac goes on with version {version.number}.</PlaceText>
          </p>
        </Warning>
      )}
    </>
  );
}
