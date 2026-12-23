import type { JoinedLibrary, OwnCopy } from '@mesa/core';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { PlaceText } from '@/lib/place/PlaceText';
import { standsWords } from '../libraryWords';

/** What an own copy is for now, and how its pull request stands. */
export function OwnCopyNote({ library, copy }: { library: JoinedLibrary; copy: OwnCopy }) {
  const stands = standsWords(copy);
  return (
    <>
      <PlaceText>
        {copy.used
          ? `You are using your own version.${stands ? '' : ' Try it in a session. If it is better, propose it.'}`
          : `Your own version is not in use. This Mac uses ${library.name}'s.`}
      </PlaceText>
      {copy.used && copy.unread && ' It was written to since, which is not in use yet.'}
      {copy.behind && ` ${library.name} changed this skill after you made yours.`}
      {library.way === 'signed' && ' Propose it with: mesa library propose.'}
      {stands && copy.url && (
        <>
          {' '}
          <ExternalLink href={copy.url}>{stands}</ExternalLink>
        </>
      )}
    </>
  );
}
