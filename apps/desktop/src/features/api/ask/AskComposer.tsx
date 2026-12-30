import { agentLabel, GENERAL_PROJECT } from '@mesa/core/browser';
import { ArrowUp } from 'lucide-react';
import type { Ref } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { ModelField } from '@/features/models/ModelField';
import { AttachmentsField } from './AttachmentsField';
import { MessagePreview } from './MessagePreview';
import type { useAsk } from './useAsk';

export function AskComposer({
  s,
  goal,
  requestName,
}: {
  s: ReturnType<typeof useAsk>;
  goal: Ref<HTMLTextAreaElement>;
  requestName: string | undefined;
}) {
  const removed = (['request', 'response'] as const).filter(
    (part) => s.has[part] && !s.attached(part),
  );
  const submit = s.acting
    ? s.active
      ? 'Sending...'
      : 'Starting...'
    : s.active
      ? 'Send follow-up'
      : s.holder
        ? 'Ask in existing session'
        : 'Start session';
  return (
    <form
      className="grid shrink-0 grid-cols-[minmax(0,1fr)] gap-1 px-3 pb-3"
      onSubmit={(event) => {
        if (event.currentTarget !== event.target) return;
        event.preventDefault();
        if (s.ready) void s.send();
      }}
    >
      <ErrorLine>{s.refused}</ErrorLine>
      {s.mode === 'request' && !s.canEditRequest && (
        <p role="status">
          Fix request needs the current draft attached. Switch to Ask to continue without a
          correction.
        </p>
      )}
      {!s.active && s.working && (
        <Working>This session is busy. Wait for it to finish or choose Main checkout.</Working>
      )}
      {s.attached('response') && (
        <p className="text-muted-foreground text-xs">
          Response values may be masked. Review context to see what the agent receives.
        </p>
      )}
      {s.waits && <p>Finish the pending prompt in the linked session to continue.</p>}
      {!s.active && s.kind !== 'ask' && s.preview?.finding && (
        <p className="text-muted-foreground text-xs">{s.preview.finding.title}</p>
      )}
      <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-1 rounded-xl border border-input bg-background p-2 focus-within:border-ring focus-within:ring-1 focus-within:ring-ring">
        {s.previewError ? (
          <RetryAlert
            title="Cannot prepare the context"
            message={s.previewError}
            onRetry={s.retry}
          />
        ) : s.preview ? (
          <AttachmentsField
            attachments={s.preview.attachments}
            requestName={requestName}
            project={s.project.value}
            reused={s.reused}
            removed={removed}
            remembered={
              removed.some(s.remembered) &&
              (s.held
                ? 'Start a new conversation in Main checkout to leave it out.'
                : 'Start a new conversation to leave it out.')
            }
            onToggle={s.toggle}
            held={s.held}
            onStartWithout={s.startWithout}
            onRemoveProject={s.active ? undefined : () => s.project.onChange(GENERAL_PROJECT)}
            disabled={s.acting}
          />
        ) : (
          <Working>Masking values...</Working>
        )}

        <Textarea
          ref={goal}
          aria-label={s.active ? 'Follow-up' : 'Question'}
          id="api-ask-goal"
          rows={2}
          className="max-h-40 resize-none border-0 px-1 shadow-none focus-visible:ring-0 dark:bg-transparent"
          placeholder={
            s.active
              ? 'Ask a follow-up...'
              : s.kind === 'ask' && s.has.request && s.attached('response')
                ? 'Type a question or choose Investigate response above'
                : 'Type a question to send'
          }
          value={s.question}
          onChange={(event) => s.write(event.target.value)}
          onKeyDown={(event) => {
            if (
              event.key === 'Enter' &&
              (event.metaKey || event.ctrlKey) &&
              !event.nativeEvent.isComposing
            ) {
              event.preventDefault();
              event.currentTarget.form?.requestSubmit();
            }
          }}
          disabled={s.acting}
        />
        <div className="flex min-w-0 items-center gap-1">
          {!s.active && (
            <div className="min-w-0 flex-1">
              {s.holder ? (
                <p className="text-sm text-muted-foreground">
                  {s.holder.agent === 'terminal'
                    ? 'A terminal holds this checkout. Choose Main checkout to start a session.'
                    : `This checkout is in use. Your question will go to ${agentLabel(s.holder.agent)} in session ${s.holder.id}.`}
                </p>
              ) : (
                <ModelField
                  compact
                  {...s.agent}
                  label="Agent"
                  agents="session"
                  disabled={s.acting}
                />
              )}
            </div>
          )}
          <Button
            type="submit"
            size="icon-sm"
            className="ml-auto"
            title={s.question.trim() ? submit : 'Type a question to send'}
            data-testid="api-ask-start"
            disabled={!s.ready}
          >
            <ArrowUp />
            <span className="sr-only">{submit}</span>
          </Button>
        </div>
      </div>
      <MessagePreview {...s.message} />
    </form>
  );
}
