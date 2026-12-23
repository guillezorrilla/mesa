import type { CompanyPart, CompanySetup, JoinedLibrary } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { Button } from '@/components/ui/button';
import { Caution } from '../../Caution';
import { Question } from '../../Question';
import type { CompanyGuide } from '../../useCompanyGuide';

const SIGNED =
  'https://github.com/guillezorrilla/mesa/blob/main/docs/adr/0042-company-library-signed-git-repository.md';

/** The library there is, who can change it, and the way to the other host. */
export function LibraryReady(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  part: CompanyPart;
  library: JoinedLibrary | undefined;
  onMove: () => void;
}) {
  const { guide, setup, part, library } = props;
  const at = setup.library ?? {
    host: library?.host ?? 'GitHub',
    repository: library?.repository ?? '',
  };
  const skills = library?.skills.length ?? 0;
  const go = async () => {
    const next = part.done && part.picked ? setup : await guide.set('library', {});
    if (next) guide.next(next);
  };
  return (
    <Question
      guide={guide}
      title="Your shared library is ready"
      why={`It is in ${at.repository}${skills ? `, with ${counted(skills, 'skill')}` : ''}. You choose who gets it when you invite people.`}
      next="Continue"
      onNext={() => void go()}
      other={{
        label: part.picked ? 'Leave it out' : 'Not now',
        onClick: () => void guide.later('library').then((next) => next && guide.next(next)),
      }}
    >
      {library?.way !== 'signed' && library?.asksApproval !== true && (
        <Caution>
          Anyone who can write there can change a skill for everyone. On {at.host},{' '}
          {library?.rulesPage ? (
            <ExternalLink href={library.rulesPage}>ask for a second person's approval</ExternalLink>
          ) : (
            "ask for a second person's approval"
          )}
          .{at.host === 'Bitbucket' && ' Bitbucket only enforces that on its Premium plan.'}
          {at.host === 'GitHub' && ' For a private repository, GitHub needs a paid plan for that.'}
        </Caution>
      )}
      {library?.way === 'signed' ? (
        <Muted>
          Its changes are <ExternalLink href={SIGNED}>signed by two people</ExternalLink>, which
          only works on GitHub. So it cannot move to Bitbucket.
        </Muted>
      ) : (
        library && (
          <div className="flex items-center gap-1 text-muted-foreground text-sm">
            Changing to {at.host === 'GitHub' ? 'Bitbucket' : 'GitHub'}?
            <Button
              type="button"
              variant="link"
              size="sm"
              className="px-1"
              data-testid="library-move"
              onClick={props.onMove}
            >
              Move your library
            </Button>
          </div>
        )
      )}
      {library?.way !== 'signed' && at.host === 'GitHub' && (
        <Muted size="xs">
          For the strictest way, with roles and two signatures, see{' '}
          <ExternalLink href={SIGNED}>signed approvals</ExternalLink>.
        </Muted>
      )}
      <Muted size="xs">
        The library never changes your rules, sign-in or record. Only the file on your Macs does.
      </Muted>
    </Question>
  );
}
