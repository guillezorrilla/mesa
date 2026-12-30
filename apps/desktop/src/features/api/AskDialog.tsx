import { type ApiAskKind, type ApiRequest, agentLabel, GENERAL_PROJECT } from '@mesa/core/browser';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useOpenFile } from '@/features/files/useOpenFile';
import { ModelField } from '@/features/models/ModelField';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { AttachmentsField } from './ask/AttachmentsField';
import { ConversationPanel } from './ask/ConversationPanel';
import { CoveragePanel } from './ask/CoveragePanel';
import { MessagePreview } from './ask/MessagePreview';
import { changeTurn } from './ask/threads';
import { type AskProps, useAsk } from './ask/useAsk';
import type { OpenEvidence } from './ask/useEvidence';

const kinds: [ApiAskKind, string][] = [
  ['ask', 'Ask'],
  ['investigate', 'Investigate'],
  ['tests', 'Suggest tests'],
];

/** Questions about the open exchange, each answered by a real Mesa session kept with it. */
export function AskDialog(
  props: AskProps & {
    onRequest: (request: ApiRequest) => void;
    onSession: (id: string) => void;
    onFile: OpenEvidence;
    close: () => void;
  },
) {
  const { thread, change, sessions, request, close } = props;
  const s = useAsk(props);
  const openFile = useOpenFile();
  // Closed first: the studio is kept hidden behind the session, and shows the exchange on return.
  const leave = (go: () => void) => {
    close();
    go();
  };
  const earlier = thread.conversations.filter((each) => each !== s.active);
  const removed = (['request', 'response'] as const).filter(
    (part) => s.has[part] && !s.attached(part),
  );
  return (
    <ActionDialog
      title={request ? `Ask AI about ${request.name}` : 'Ask AI'}
      description="Your question goes to a Mesa session with only the context shown here and Mesa's standing instructions. Values are masked."
      testId="api-ask"
      size="large"
      kept
      cancel="Close"
      error={s.refused}
      note={
        s.waits
          ? 'The agent is waiting for you. Answer it in its session first.'
          : (s.active || s.holder) && s.working
            ? 'Wait for the answer or stop the agent to follow up.'
            : undefined
      }
      aside={
        s.active && (
          <Button
            type="button"
            variant="ghost"
            disabled={s.acting}
            onClick={() => change(() => ({ active: undefined }))}
          >
            New conversation
          </Button>
        )
      }
      submit={{
        testId: 'api-ask-start',
        label: s.acting
          ? s.active
            ? 'Sending...'
            : 'Starting...'
          : s.active
            ? 'Send follow-up'
            : s.holder
              ? 'Ask in existing session'
              : 'Start session',
        disabled: !s.ready,
      }}
      onCancel={() => {
        if (!s.acting) close();
      }}
      onSubmit={() => {
        if (s.ready) void s.send();
      }}
    >
      {earlier.length > 0 && (
        <FoldGroup name="Earlier conversations" count={earlier.length} folded={!!s.active}>
          <ul className="grid gap-1">
            {earlier.map((each) => (
              <li key={each.session} className="flex items-center gap-2 text-sm">
                <span className="min-w-0 flex-1 truncate">{each.turns[0]?.question}</span>
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  disabled={s.acting}
                  onClick={() => change(() => ({ active: each.session }))}
                >
                  Continue
                </Button>
              </li>
            ))}
          </ul>
        </FoldGroup>
      )}
      {props.sent && (
        <p className="text-muted-foreground text-xs">
          The draft changed. This question uses the original exchange and excludes your edits.
        </p>
      )}
      {s.active && (
        <ConversationPanel
          key={s.active.session}
          conversation={s.active}
          row={sessions.find((row) => row.id === s.active?.session)}
          request={props.sent && !s.active.turns.at(-1)?.applied ? undefined : request}
          onRequest={props.onRequest}
          onTurn={(turn, patch) =>
            change((now) => changeTurn(now, s.active?.session ?? '', turn, patch))
          }
          onSession={(id) => leave(() => props.onSession(id))}
          onFile={(project, file) => leave(() => props.onFile(project, file))}
        />
      )}
      {request && (
        <SegmentedControl<ApiAskKind>
          label="Question type"
          options={kinds}
          value={s.kind}
          onChange={(kind) => change(() => ({ kind }))}
          disabled={s.acting}
          wide
        />
      )}
      {s.kind === 'tests' && s.preview && (
        <CoveragePanel
          coverage={s.preview.coverage}
          question={s.question}
          write={s.write}
          disabled={s.acting}
          open={(path, line) =>
            void openFile(
              s.project.value,
              { path, line, checkout: s.preview?.coverage?.checkout ?? s.message.code.checkout },
              {},
              (file) => leave(() => props.onFile(s.project.value, file)),
            )
          }
        />
      )}
      <div className="grid gap-2">
        <Label htmlFor="api-ask-goal">{s.active ? 'Follow-up' : 'Question'}</Label>
        {s.kind !== 'ask' && s.preview?.finding && (
          <p className="text-muted-foreground text-xs">{s.preview.finding.title}</p>
        )}
        <Textarea
          id="api-ask-goal"
          rows={3}
          className="bg-background"
          placeholder="What would you like to know?"
          value={s.question}
          onChange={(event) => s.write(event.target.value)}
          disabled={s.acting}
        />
      </div>
      {s.previewError ? (
        <RetryAlert title="Cannot prepare the context" message={s.previewError} onRetry={s.retry} />
      ) : s.preview ? (
        <AttachmentsField
          attachments={s.preview.attachments}
          reused={s.reused}
          removed={removed}
          remembered={
            removed.some(s.remembered) &&
            (s.held
              ? 'Start a new conversation in Main checkout to leave it out.'
              : 'Start a new conversation to leave it out.')
          }
          onToggle={s.toggle}
          onRemoveProject={s.active ? undefined : () => s.project.onChange(GENERAL_PROJECT)}
          disabled={s.acting}
        />
      ) : (
        <Working>Masking values...</Working>
      )}
      <MessagePreview {...s.message} />
      {!s.active && (
        <div>
          <ProjectField {...s.project} general disabled={s.acting} />
          {s.checkout && (
            <SegmentedControl
              label="Session checkout"
              options={[
                ['source', 'Source checkout'],
                ['main', 'Main checkout'],
              ]}
              {...s.checkout}
              disabled={s.acting}
              wide
            />
          )}
          {s.holder ? (
            <p className="text-sm text-muted-foreground">
              {s.holder.agent === 'terminal'
                ? 'A terminal holds this checkout. Choose Main checkout to start a session.'
                : `This checkout is in use. Your question will go to ${agentLabel(s.holder.agent)} in session ${s.holder.id}.`}
            </p>
          ) : (
            <ModelField {...s.agent} label="Agent" agents="session" disabled={s.acting} />
          )}
        </div>
      )}
      {s.kind === 'investigate' && s.general && !s.active && (
        <p className="text-muted-foreground text-xs">
          Choose a project to trace the handler, validator and tests.
        </p>
      )}
    </ActionDialog>
  );
}
