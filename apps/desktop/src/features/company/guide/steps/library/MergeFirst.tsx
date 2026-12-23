import type { AskedAdoption, CompanySetup } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { GuideRow } from '../../GuideRow';
import { Question } from '../../Question';
import type { CompanyGuide } from '../../useCompanyGuide';

/** The pull request that makes a repository the library, until its team merged it. */
export function MergeFirst(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  asked: AskedAdoption;
  onMerged: () => void;
  onBack: () => void;
}) {
  const { guide, asked } = props;
  const { leavesOut } = asked;
  const merged = async () => {
    const adopted = await guide.run('library.adopt', {
      repository: asked.url,
      name: props.setup.name,
      merged: true,
    });
    if (adopted) props.onMerged();
  };
  return (
    <Question
      guide={guide}
      title={`One thing to merge on ${asked.host}`}
      why={`Mesa opened a pull request in ${asked.repository}. Nobody gets the skills until your team merges it.`}
      next="It is merged"
      working="Looking..."
      onNext={() => void merged()}
      other={{ label: 'Back', onClick: props.onBack }}
    >
      <p className="text-sm">
        <ExternalLink href={asked.page}>Open pull request {asked.number}</ExternalLink>
      </p>
      <div>
        <p className="font-medium text-sm">What it changes</p>
        <ul>
          <GuideRow title="Adds one small file" line="library.yaml, with your company's name" />
          {leavesOut.length > 0 && (
            <GuideRow
              title={`Leaves out ${counted(leavesOut.length, 'skill')} until ${leavesOut.length === 1 ? 'it is' : 'they are'} fixed`}
              line={leavesOut.map(({ name, why }) => (
                <span key={name} className="block">
                  {name}: {why}
                </span>
              ))}
            />
          )}
        </ul>
      </div>
    </Question>
  );
}
