import type { ProjectRow } from '@mesa/core';
import { MessageCircleQuestion, UserCheck } from 'lucide-react';
import { AdvisorField } from '@/features/bots/advisor/AdvisorField';
import { advisorsOf, checksWord } from '@/features/bots/advisor/advisors';
import { botLabel } from '@/features/bots/botName';
import { useBotsContext } from '@/features/bots/useBots';
import { orInherit } from '../controls/orInherit';
import { TextField } from '../controls/TextField';
import { commaList } from '../controls/textLists';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';

/** The advisor of the project's new sessions, and what one always leaves to the person. */
export function AdvisorSection(props: {
  project: ProjectRow;
  disabled: boolean;
  onSave: (path: string, value: unknown) => void;
}) {
  const bots = useBotsContext()?.bots;
  const advisors = advisorsOf(bots);
  const own = props.project.overrides.advisor;
  // With none of its own, the advisor that advises it by itself (its Advises).
  const advising = bots?.find(({ advising }) => advising?.includes(props.project.name))?.name;
  const mode = advisors.find(({ name }) => name === (own?.name ?? advising))?.advisorMode;
  return (
    <SettingSection
      id="project-advisor"
      title="Advisor"
      description="The bot this project's sessions ask and check with before you"
    >
      <SettingRow
        icon={MessageCircleQuestion}
        title="Advisor of new sessions"
        description={
          !own?.name && advising
            ? `${botLabel(advising)} advises them, by its Advises setting. Pick one here to give this project its own.`
            : advisors.length || own?.name
              ? "Sessions ask it for project decisions before asking you. A bot's own advisor comes first."
              : 'You have no advisor yet: New bot makes one from the Advisor template.'
        }
        keywords="project advisor questions plan pull request check"
        htmlFor="project-advisor-name"
        control={
          <AdvisorField
            id="project-advisor-name"
            advisors={advisors}
            others={[['', advising ? `${botLabel(advising)}, by its Advises` : 'Nobody']]}
            value={own?.name ?? ''}
            checks={checksWord(own?.checks)}
            disabled={props.disabled || !(advisors.length || own?.name)}
            onAdvisor={(name) => props.onSave('advisor.name', name || undefined)}
            onChecks={(check) => props.onSave('advisor.checks', check ? [check] : undefined)}
          />
        }
      />
      {!mode && (
        <SettingRow
          icon={UserCheck}
          title="Paths a person signs off"
          description="Files, folders or patterns. Migrations, dependencies and CI always come to you."
          keywords="project advisor sign off human review paths"
          htmlFor="project-advisor-human"
          control={
            <TextField
              id="project-advisor-human"
              value={own?.human?.join(', ') ?? ''}
              placeholder="e.g. billing, db/*.sql"
              parse={orInherit(commaList)}
              onSave={(value) => props.onSave('advisor.human', value)}
            />
          }
        />
      )}
    </SettingSection>
  );
}
