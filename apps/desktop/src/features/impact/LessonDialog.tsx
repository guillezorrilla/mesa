import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { Feedback } from './useFeedback';

export function LessonDialog({ feedback }: { feedback: Feedback }) {
  const { draft, preview, busy, error } = feedback;
  if (!draft) return null;
  return (
    <ActionDialog
      testId="lesson-dialog"
      title={preview ? 'Review lesson' : 'Remember this'}
      description="Private advice for matching prompts. This never grants permission or changes guardrails."
      error={error}
      submit={{
        testId: 'lesson-submit',
        label: busy ? 'Working...' : preview ? 'Approve and save' : 'Preview lesson',
        disabled: busy || !draft.lesson.trim() || !draft.when.trim(),
      }}
      onCancel={() => !busy && feedback.close()}
      onSubmit={feedback.submit}
      aside={
        preview && (
          <Button type="button" variant="ghost" onClick={feedback.edit} disabled={busy}>
            Edit
          </Button>
        )
      }
    >
      {preview ? (
        <>
          <p className="break-words rounded-md bg-muted p-3 text-sm">{preview.lesson}</p>
          <div className="space-y-1 break-words text-sm">
            <p>
              Project: <strong>{preview.project}</strong>
            </p>
            <p>All task words: {preview.when}</p>
            <p>Path: {preview.path ?? 'Any path'}</p>
            <p>Tool: {preview.tool ?? 'Any tool'}</p>
            <p className="text-muted-foreground text-xs">Source: Impact {preview.source}</p>
            {preview.supersedes && <p>Replaces {preview.supersedes}</p>}
          </div>
          <p className="text-muted-foreground text-xs">
            Undo stops future advice. The vault keeps the decision and any replacement history.
          </p>
        </>
      ) : (
        <>
          <p className="text-sm">
            Project: <strong>{draft.project}</strong>
          </p>
          {(
            [
              ['lesson', 'What should the agent do?', 'Install dependencies before building'],
              ['when', 'Task must mention all these words', 'build'],
              ['path', 'Project path (optional)', 'mobile'],
              ['tool', 'Tool name (optional)', 'pnpm'],
            ] as const
          ).map(([key, label, placeholder]) => (
            <div key={key} className="grid gap-2">
              <Label htmlFor={`lesson-${key}`}>{label}</Label>
              <Input
                id={`lesson-${key}`}
                placeholder={placeholder}
                value={draft[key] ?? ''}
                disabled={busy}
                onChange={(e) => feedback.setDraft({ ...draft, [key]: e.target.value })}
              />
            </div>
          ))}
        </>
      )}
    </ActionDialog>
  );
}
