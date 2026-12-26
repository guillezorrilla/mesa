import type { CompanyPart, CompanySetup, LibraryLook } from '@mesa/core';
import { useState } from 'react';
import { RetryAlert } from '@/components/status/RetryAlert';
import { useCommand } from '@/lib/calls/useCommand';
import { Middle } from '../../Middle';
import type { CompanyGuide } from '../../useCompanyGuide';
import { AskLibrary } from './AskLibrary';
import { FoundSkills } from './FoundSkills';
import { LibraryReady } from './LibraryReady';
import { MergeFirst } from './MergeFirst';
import { MoveLibrary } from './MoveLibrary';

/** The shared library: whether, from where, and once it is there, where it is. */
export function LibraryStep(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  part: CompanyPart;
}) {
  const { guide, part } = props;
  const status = useCommand('library.status');
  /** What the person went to: the question, what was found in a repository, or the move. */
  const [at, setAt] = useState<'ask' | 'move' | LibraryLook>();
  if (!status.data)
    return status.error ? (
      <RetryAlert
        title="Your library could not be read"
        message={status.error.message}
        onRetry={() => void status.refresh()}
      />
    ) : (
      <Middle>Reading your library</Middle>
    );
  const library = status.data.joined ? status.data : undefined;
  const asked = status.data.joined ? undefined : status.data.asked;
  /** It is there: this setup hands it out, wherever this Mac's own is. */
  const use = async (invitation?: string) => {
    await guide.set('library', invitation ? { 'library.invitation': invitation } : {});
    await status.refreshEverywhere();
    setAt(undefined);
  };
  if (library && at === 'move')
    return (
      <MoveLibrary
        {...props}
        library={library}
        onMoved={(invitation) => void use(invitation)}
        onBack={() => setAt(undefined)}
      />
    );
  if (library || (part.picked && part.done))
    return <LibraryReady {...props} library={library} onMove={() => setAt('move')} />;
  if (typeof at === 'object')
    return (
      <FoundSkills
        {...props}
        look={at}
        onAsked={() => void status.refreshEverywhere().then(() => setAt(undefined))}
        onMade={(invitation) => void use(invitation)}
        onBack={() => setAt('ask')}
      />
    );
  if (asked && at === undefined)
    return (
      <MergeFirst
        {...props}
        asked={asked}
        onMerged={() => void use()}
        onBack={() => {
          guide.clear();
          setAt('ask');
        }}
      />
    );
  return <AskLibrary {...props} onFound={setAt} onMade={(invitation) => void use(invitation)} />;
}
