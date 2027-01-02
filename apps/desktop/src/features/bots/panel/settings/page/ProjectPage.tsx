import { GENERAL_PROJECT } from '@mesa/core/browser';
import { Muted } from '@/components/text/Muted';
import { Switch } from '@/components/ui/switch';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { ProjectTicks } from '@/features/sessions/fields/ProjectTicks';
import { useCommand } from '@/lib/calls/useCommand';
import { botLabel } from '../../../botName';
import { SettingLine, Waits, WidenWarning } from '../../../edit/SettingLine';
import type { PageProps } from '../settingsWork';

/** The projects the bot works on, and whether Mesa keeps it to them. */
export function ProjectPage({ work, draft }: PageProps) {
  const projects = useCommand('projects.list').data;
  const { words, edit } = draft;
  const label = botLabel(work.bot.name);
  const only = words.onlyProjects === 'true';
  const others = words.otherProjects.split(',').filter(Boolean);
  // One that is registered no more can still be unticked.
  const names = [...new Set([...(projects ?? []).map(({ name }) => name), ...others])];
  const rest = names.filter((name) => name !== words.project);
  return (
    <>
      <SettingLine
        label="Where its chat runs"
        htmlFor="bot-project"
        hint={only ? 'Its main project.' : 'Its workers can start in any project.'}
        waits={draft.waits('project')}
        control={
          <div className="w-full">
            <ProjectField
              id="bot-project"
              framed
              projects={projects}
              general
              value={words.project || GENERAL_PROJECT}
              onChange={(name) => edit({ project: name === GENERAL_PROJECT ? '' : name })}
            />
          </div>
        }
      />
      {words.project && (
        <>
          {rest.length > 0 && (
            <section aria-label="Other projects" className="space-y-1.5">
              <p className="text-sm">Also works on</p>
              <Muted size="xs">
                Their tickets and pull requests can ask it, and its instructions name them.
              </Muted>
              <ProjectTicks
                id="bot-other-projects"
                label="Other projects"
                projects={rest}
                chosen={others}
                onChange={(chosen) => edit({ otherProjects: chosen.join(',') })}
              />
              {draft.waits('otherProjects') && <Waits />}
            </section>
          )}
          <SettingLine
            label="Only these projects"
            htmlFor="bot-only-projects"
            hint="Mesa refuses it a worker, a rule or a ticket change in any other project, and its vault searches stay in these."
            control={
              <Switch
                id="bot-only-projects"
                checked={only}
                onCheckedChange={(on) => edit({ onlyProjects: String(on) })}
              />
            }
          >
            {draft.widens('onlyProjects') && (
              <WidenWarning
                bot={label}
                title={`${label} may work in any project`}
                onAgree={draft.agree}
                onCancel={draft.cancel}
              >
                Mesa no longer refuses it workers, rules and ticket changes outside its projects.
              </WidenWarning>
            )}
            <Muted size="xs">
              This is not a wall around its agent. It can still read other folders on this Mac,
              unless its permission mode stops it, and use its own tools, such as gh, anywhere.
            </Muted>
          </SettingLine>
        </>
      )}
    </>
  );
}
