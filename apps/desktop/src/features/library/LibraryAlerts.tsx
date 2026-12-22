import type { JoinedLibrary } from '@mesa/core';
import { TriangleAlert } from 'lucide-react';
import { ExternalLink } from '@/components/ExternalLink';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';

/** Why this profile is not in the library its company names yet. */
export function WaitingAlert({ why }: { why: string | undefined }) {
  if (!why) return null;
  return (
    <Alert className="[&>svg]:text-state-waiting" data-testid="library-waiting">
      <TriangleAlert aria-hidden />
      <AlertTitle>This profile is not in your company's library yet</AlertTitle>
      <AlertDescription>
        <p className="break-words">{why}</p>
      </AlertDescription>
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
      <WaitingAlert why={library.waiting} />
      {refused.length > 0 && (
        <Alert className="[&>svg]:text-state-waiting" data-testid="library-refused">
          <TriangleAlert aria-hidden />
          <AlertTitle>The newest change is not in use on this Mac</AlertTitle>
          <AlertDescription>
            {refused.map((one) => (
              <p key={`${one.kind}-${one.number}`} className="break-words">
                {one.why}
              </p>
            ))}
            <p>
              {library.way === 'pull-requests' && `${library.host} shows it as merged. `}This Mac
              keeps version {version.number} until it is mended there.
            </p>
          </AlertDescription>
        </Alert>
      )}
      {library.started && library.asksApproval === false && (
        <Alert className="[&>svg]:text-state-waiting" data-testid="library-no-approval">
          <TriangleAlert aria-hidden />
          <AlertTitle>{library.host} does not ask for an approval</AlertTitle>
          <AlertDescription>
            <p>One person alone can change a skill on every Mac. {library.approvalRule}</p>
            {library.rulesPage && (
              <ExternalLink href={library.rulesPage}>
                Open the settings on {library.host}
              </ExternalLink>
            )}
          </AlertDescription>
        </Alert>
      )}
      {problem && (
        <Alert className="[&>svg]:text-state-waiting" data-testid="library-problem">
          <TriangleAlert aria-hidden />
          <AlertTitle>The library was not reached</AlertTitle>
          <AlertDescription>
            <p className="break-words">{problem}</p>
            <p>This Mac goes on with version {version.number}.</p>
          </AlertDescription>
        </Alert>
      )}
    </>
  );
}
