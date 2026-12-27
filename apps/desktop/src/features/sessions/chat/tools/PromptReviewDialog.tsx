import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Textarea } from '@/components/ui/textarea';
import { GuardrailDialog } from '../../dialogs/GuardrailDialog';
import { useChatAssist } from './useChatAssist';

export function PromptReviewDialog(props: {
  session: string;
  voice: boolean;
  draft: string;
  close: () => void;
  apply: (next: string) => void;
}) {
  const [original] = useState(props.draft);
  const [text, set] = useState(props.voice ? '' : original);
  const [ready, review] = useState(props.voice);
  const { pending: busy, error, send, guard } = useChatAssist(props.session);
  const changed = props.draft !== original;
  const request = () =>
    send('rewrite', text, (reply) => {
      set(reply);
      review(true);
    });
  const title = props.voice ? 'Dictation' : ready ? 'Review rewrite' : 'Optimize prompt';
  return (
    <ActionDialog
      title={title}
      testId="prompt-review"
      size="medium"
      description={
        props.voice
          ? 'Use your Mac’s Dictation shortcut in this field, then check the transcript before inserting it.'
          : ready
            ? 'Edit the suggestion or cancel to keep the original.'
            : 'Send this text alone to your session agent in a separate request. Review the rewrite before using it.'
      }
      error={changed ? 'Your draft changed. Close this preview and try again.' : error?.message}
      submit={{
        label: props.voice
          ? 'Insert transcript'
          : ready
            ? 'Use rewrite'
            : busy
              ? 'Optimizing...'
              : 'Optimize prompt',
        testId: 'apply-prompt',
        disabled: busy || changed || !text.trim(),
      }}
      onCancel={props.close}
      onSubmit={() => {
        if (!ready) {
          request();
          return;
        }
        if (!changed && text.trim())
          props.apply(
            props.voice ? [original, text.trim()].filter(Boolean).join(' ') : text.trim(),
          );
      }}
    >
      {guard && <GuardrailDialog action="send" {...guard} />}
      {ready && !props.voice && (
        <p className="mb-3 max-h-32 overflow-auto whitespace-pre-wrap break-words text-sm text-muted-foreground">
          {original}
        </p>
      )}
      <Textarea
        autoFocus
        aria-label={title}
        rows={6}
        className="min-h-32"
        readOnly={busy}
        value={text}
        onChange={(e) => set(e.target.value)}
      />
    </ActionDialog>
  );
}
