import { AGENT_LABELS } from '@mesa/core/browser';
import { useCommand } from '@/lib/calls/useCommand';
import { AdvisesField } from '../../../advisor/AdvisesField';
import { AdvisorField } from '../../../advisor/AdvisorField';
import { AdvisorModeField } from '../../../advisor/AdvisorModeField';
import { advisorsOf, isAdvisor } from '../../../advisor/advisors';
import { botLabel } from '../../../botName';
import { SettingLine, Waits, WidenWarning } from '../../../edit/SettingLine';
import { SavedInput } from '../SavedInput';
import type { PageProps } from '../settingsWork';

/** Who advises the bot; for an advisor, which has none, how it advises and where. */
export function AdvisorPage(props: PageProps) {
  return isAdvisor(props.work.detail) ? <Advising {...props} /> : <Advised {...props} />;
}

function Advised({ bots, work, draft }: PageProps) {
  const { words, edit } = draft;
  const { agent, name } = work.detail;
  const advisors = advisorsOf(bots.bots);
  const mode = advisors.find((each) => each.name === words.advisor)?.advisorMode;
  const answers = `It answers the questions of ${botLabel(name)} and its workers first.`;
  const plans =
    words.advisor && mode !== 'questions' && (mode || words.advisorChecks !== 'pull-request');
  return (
    <SettingLine
      label="Who advises it"
      htmlFor="bot-advisor"
      hint={
        plans && agent !== 'claude'
          ? `${answers} Mesa asks ${AGENT_LABELS[agent]} for its plan, and cannot hold it.`
          : answers
      }
      waits={draft.waits('advisor', 'advisorChecks')}
      control={
        <AdvisorField
          id="bot-advisor"
          advisors={advisors}
          others={[['', 'Nobody']]}
          value={words.advisor}
          checks={words.advisorChecks}
          onAdvisor={(advisor) => edit(advisor ? { advisor } : { advisor, advisorChecks: '' })}
          onChecks={(advisorChecks) => edit({ advisorChecks })}
        />
      }
    />
  );
}

function Advising({ work, draft }: PageProps) {
  const { words, edit } = draft;
  const projects = useCommand('projects.list').data;
  return (
    <>
      {words.advisorMode && (
        <div className="space-y-2">
          <AdvisorModeField
            mode={words.advisorMode}
            onChange={(advisorMode) => edit({ advisorMode })}
          />
          {draft.waits('advisorMode') && <Waits />}
          {draft.widens('advisorMode') && (
            <WidenWarning
              bot={botLabel(work.bot.name)}
              title="Team lead can assign work"
              onAgree={draft.agree}
              onCancel={draft.cancel}
            >
              The advisor can direct workers on authorized tasks in the projects it advises.
            </WidenWarning>
          )}
        </div>
      )}
      {work.detail.advisorLines !== undefined && (
        <SettingLine
          label="Review limit"
          htmlFor="bot-advisor-lines"
          hint="How many changed lines it can sign off on its own."
          waits={draft.waits('advisorLines')}
          control={
            <SavedInput
              id="bot-advisor-lines"
              type="number"
              min={1}
              className="w-28"
              saved={String(work.detail.advisorLines)}
              needed="Enter a number of lines, 1 or more."
              onSave={(advisorLines) => edit({ advisorLines })}
              onRevert={draft.forgive}
            />
          }
        />
      )}
      <AdvisesField
        id="bot-advises"
        mode={words.advisorMode || undefined}
        value={words.advises}
        project={words.project || undefined}
        projects={(projects ?? []).map(({ name }) => name)}
        onChange={(advises) => edit({ advises })}
      />
    </>
  );
}
