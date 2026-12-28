import { GENERAL_PROJECT, monitorSources } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { StepStack } from '@/components/steps/StepStack';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { InstallFailure } from '../../scheduler/SchedulerStep';
import { SchedulePicker } from '../SchedulePicker';
import { MonitorScope } from './MonitorScope';
import { type Monitor, responses, sourcesReady, turnEstimate } from './sources';
import { type MonitorProps, useMonitor } from './useMonitor';

export function MonitorDialog(props: MonitorProps) {
  const state = useMonitor(props);
  const { step, go, watch, rows, project, detail, servers, acting, installs, scheduler } = state;
  const { rule } = props;
  const needsProject = state.file || state.response === 'pr';
  const ready =
    step === 0
      ? !!watch.trim() && sourcesReady(rows)
      : step === 1
        ? !!state.title.trim() && (!needsProject || project !== GENERAL_PROJECT)
        : true;
  const save = rule ? 'Save monitor' : 'Add monitor';
  const label =
    step < 2
      ? 'Continue'
      : installs
        ? scheduler.failed
          ? 'Try again'
          : 'Install scheduler and save'
        : save;
  return (
    <ActionDialog
      setup
      testId="monitor-dialog"
      title={rule ? 'Edit monitor' : 'Add monitor'}
      description={`Ask ${props.bot} to check these sources together. Keep credentials out of these fields.`}
      size="medium"
      aside={
        step > 0 && (
          <Button type="button" variant="ghost" disabled={acting} onClick={() => go(step - 1)}>
            Back
          </Button>
        )
      }
      submit={{ label, testId: 'monitor-submit', disabled: acting || !ready }}
      onCancel={props.onClose}
      onSubmit={state.submit}
    >
      <StepStack
        at={step}
        onOpen={go}
        parts={[
          {
            id: 'source',
            title: step ? `${rows.map((row) => row.source).join(', ')}` : 'Choose sources',
            done: step > 0,
            opens: step > 0 && !acting,
            body: (
              <>
                <MonitorScope
                  allowStatus={
                    !state.file &&
                    (!rule ||
                      (!!rule.monitor && monitorSources(rule.monitor).some((row) => row.check)))
                  }
                  rows={rows}
                  onChange={state.setRows}
                  watch={watch}
                  onWatch={state.setWatch}
                  servers={servers.data}
                />
                <div className="space-y-1">
                  <Muted size="xs">
                    {!state.file && turnEstimate(rows, state.schedule.value)} Run now uses the
                    agent. Scheduled reads use separate credentials.
                  </Muted>
                  {servers.error && <ErrorLine>{servers.error.message}</ErrorLine>}
                  {detail.data?.permissionMode === 'read' && (
                    <ErrorLine>
                      Read only blocks MCP tools that change something or do not say they only read.
                      If this monitor needs one, choose another mode in Bot settings.
                    </ErrorLine>
                  )}
                </div>
              </>
            ),
          },
          {
            id: 'response',
            title: step > 1 ? responses[state.response] : 'Choose a response',
            done: step > 1,
            opens: step > 1 && !acting,
            body: (
              <>
                <div className="space-y-1">
                  <Label htmlFor="monitor-name">Monitor name</Label>
                  <Input
                    id="monitor-name"
                    maxLength={80}
                    value={state.title}
                    onChange={(e) => state.setName(e.target.value)}
                  />
                </div>
                <div className="space-y-1">
                  <Label htmlFor="monitor-project">Project</Label>
                  <ProjectField
                    id="monitor-project"
                    framed
                    general
                    projects={state.projects.data}
                    value={project}
                    onChange={state.setProject}
                  />
                  {state.projects.error && <ErrorLine>{state.projects.error.message}</ErrorLine>}
                </div>
                <div className="space-y-1">
                  <Label htmlFor="monitor-response">When something changes</Label>
                  <NativeSelect
                    id="monitor-response"
                    value={state.response}
                    onChange={(e) => state.chooseResponse(e.target.value as Monitor['response'])}
                  >
                    {Object.entries(responses).map(([key, text]) => (
                      <option key={key} value={key}>
                        {text}
                      </option>
                    ))}
                  </NativeSelect>
                  <Muted size="xs">
                    The bot checks previous findings for duplicates.{' '}
                    {state.writes
                      ? 'This action may write to an external service. The bot’s permissions still apply.'
                      : 'The bot is asked to leave code and external systems unchanged.'}
                  </Muted>
                  {needsProject && project === GENERAL_PROJECT && (
                    <ErrorLine>Choose a registered project for a relay file or draft PR.</ErrorLine>
                  )}
                </div>
              </>
            ),
          },
          {
            id: 'timing',
            title: 'Set timing and permission',
            done: false,
            opens: false,
            body: (
              <>
                {!state.relay && (
                  <div className="space-y-1">
                    <Label htmlFor="monitor-trigger">Check</Label>
                    <NativeSelect
                      id="monitor-trigger"
                      disabled={rows.some((row) => row.check)}
                      value={state.file ? 'file' : 'cron'}
                      onChange={(e) => state.setEvent(e.target.value === 'file')}
                    >
                      <option value="cron">On a schedule</option>
                      <option value="file" disabled={project === GENERAL_PROJECT}>
                        When a local relay file changes
                      </option>
                    </NativeSelect>
                  </div>
                )}
                {state.file ? (
                  <div className="space-y-1">
                    <Label htmlFor="monitor-file">Relay file within the project</Label>
                    <Input
                      id="monitor-file"
                      name="file"
                      defaultValue={rule?.file}
                      placeholder=".events/builds"
                      required={step === 2}
                    />
                    <Muted size="xs">
                      Have a trusted relay write a new event ID here. The first check sets the
                      baseline. Changes wake the bot on the next scheduler tick. It reads the source
                      for details.
                    </Muted>
                  </div>
                ) : (
                  <SchedulePicker {...state.schedule} />
                )}
                <div className="space-y-1">
                  <Label htmlFor="monitor-permission">Permission</Label>
                  <NativeSelect
                    id="monitor-permission"
                    value={state.guardrail}
                    onChange={(e) =>
                      state.setPermission(e.target.value === 'allow' ? 'allow' : 'ask')
                    }
                  >
                    <option value="allow">Run unattended</option>
                    <option value="ask">
                      {rows.some((row) => row.check)
                        ? 'Ask before sending to the agent'
                        : 'Ask before each check'}
                    </option>
                  </NativeSelect>
                  <Muted size="xs">
                    {state.enabled
                      ? state.file
                        ? 'Each relay event can use an agent turn.'
                        : turnEstimate(rows, state.schedule.value)
                      : 'This monitor stays off until you switch it on.'}{' '}
                    {installs && 'Saving installs the background scheduler on this Mac.'}
                  </Muted>
                  {scheduler.failed && <InstallFailure message={scheduler.failed} />}
                </div>
              </>
            ),
          },
        ]}
      />
    </ActionDialog>
  );
}
