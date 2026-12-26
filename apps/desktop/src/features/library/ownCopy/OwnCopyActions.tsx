import type { JoinedLibrary } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { toRead } from '../libraryWords';
import type { useCompanySkill } from '../skill/useCompanySkill';

/** The buttons of an own copy: give it up, and use it or propose it. */
export function OwnCopyActions(props: {
  library: JoinedLibrary;
  skill: ReturnType<typeof useCompanySkill>;
}) {
  const { library, skill } = props;
  if (!skill.copy) return null;
  return (
    <>
      <Button
        size="sm"
        variant="outline"
        disabled={skill.acting}
        onClick={() => skill.show('drop')}
      >
        Use {library.name}'s
      </Button>
      {toRead(skill.copy) ? (
        <Button size="sm" disabled={skill.acting} onClick={() => skill.show('read')}>
          Read your version
        </Button>
      ) : (
        library.way === 'pull-requests' && (
          <Button size="sm" disabled={skill.acting} onClick={() => skill.show('propose')}>
            {skill.copy.sent === null ? `Propose to ${library.name}` : 'Propose it again'}
          </Button>
        )
      )}
    </>
  );
}
