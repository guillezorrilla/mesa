import { counted } from '@mesa/core/browser';
import { ChevronDown, GitPullRequest, Sparkles, X } from 'lucide-react';
import { useId, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { PickMenu } from '@/components/controls/PickMenu';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { usePrText } from '@/features/git/branch/usePrText';
import { ReplaceMessageDialog } from '@/features/git/changes/ReplaceMessageDialog';
import { GuardrailDialog } from '@/features/sessions/dialogs/GuardrailDialog';
import { useCommand } from '@/lib/calls/useCommand';
import { useCreatePr } from './useCreatePr';

/** A new pull request from a checkout's branch, in place: its words, typed or written by an agent, and where it goes. */
export function PrForm(props: {
  project: string;
  checkout?: string;
  branch: string;
  /** The changed files a pull request leaves out, where they are known. */
  uncommitted?: number;
  /** A pull request discovered while the person was writing. Keep their draft to copy. */
  existing?: number;
  onClose: () => void;
  onMade: (number: number) => void;
}) {
  const target = { project: props.project, checkout: props.checkout };
  const { title, setTitle, body, setBody, writing, generate } = usePrText(target);
  const { acting, create, ask, cancelAsk } = useCreatePr(target, props.onMade);
  const branches = useCommand('git.branches', target);
  const [picked, setPicked] = useState<string>();
  const [draft, setDraft] = useState(false);
  const [replacing, setReplacing] = useState(false);
  const id = useId();
  const own = (ref: string) => ref.replace(/^origin\//, '');
  const into = picked ?? own(branches.data?.default ?? '');
  const base = into === props.branch ? '' : into;
  const bases = [
    ...new Set([
      base,
      ...(branches.data?.remotes ?? []).filter((r) => r.startsWith('origin/')).map(own),
    ]),
  ].filter((name) => name && name !== props.branch);
  const off = acting || writing;
  const write = () => {
    setReplacing(false);
    void generate(base ? `origin/${base}` : undefined);
  };
  const { uncommitted = 0 } = props;
  return (
    <form
      aria-label="New pull request"
      className="grid grid-cols-[minmax(0,1fr)] gap-3 px-3 pb-3"
      onSubmit={(event) => {
        event.preventDefault();
        if (!props.existing) void create({ title: title.trim(), body, base, draft });
      }}
    >
      <div className="flex items-center justify-between">
        <h3 className="font-medium text-sm">New pull request</h3>
        <IconButton label="Close the form" icon={X} onClick={props.onClose} />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor={`${id}-title`}>Title</Label>
        <Input
          id={`${id}-title`}
          value={title}
          disabled={off}
          onChange={(event) => setTitle(event.currentTarget.value)}
        />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor={`${id}-body`}>Description</Label>
        <Textarea
          id={`${id}-body`}
          rows={5}
          className="max-h-72"
          value={body}
          disabled={off}
          onChange={(event) => setBody(event.currentTarget.value)}
        />
      </div>
      <Button
        type="button"
        size="sm"
        variant="outline"
        className="justify-self-start"
        aria-busy={writing}
        disabled={off}
        onClick={() => (title.trim() || body.trim() ? setReplacing(true) : write())}
      >
        <Sparkles aria-hidden /> {writing ? 'Writing...' : 'Write both for me'}
      </Button>
      <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
        <span className="flex min-w-0 items-center gap-2">
          Into
          <PickMenu
            label="Into"
            search="Search branches"
            empty="No branch matches."
            items={bases.map((name) => ({ value: name, name }))}
            picked={[base]}
            onPick={setPicked}
            trigger={
              <Button
                size="sm"
                variant="outline"
                aria-label={`Into ${base}`}
                disabled={off}
                className="min-w-0 font-mono text-xs"
              >
                <span className="truncate">{base || 'Pick a branch'}</span>
                <ChevronDown aria-hidden />
              </Button>
            }
          />
        </span>
        <Label className="font-normal">
          <Checkbox
            checked={draft}
            disabled={off}
            onCheckedChange={(on) => setDraft(on === true)}
          />
          Draft
        </Label>
      </div>
      <Button type="submit" disabled={off || !!props.existing || !title.trim() || !base}>
        <GitPullRequest aria-hidden />
        {acting
          ? 'Creating...'
          : props.existing
            ? `Already open as #${props.existing}`
            : draft
              ? 'Create draft'
              : 'Create PR'}
      </Button>
      {uncommitted > 0 && (
        <Muted size="xs">
          {counted(uncommitted, 'changed file')} not committed:{' '}
          {uncommitted === 1 ? 'it stays' : 'they stay'} out.
        </Muted>
      )}
      {replacing && (
        <ReplaceMessageDialog
          words="title and description"
          onReplace={write}
          onCancel={() => setReplacing(false)}
        />
      )}
      {ask && (
        <GuardrailDialog
          action="create"
          about="this branch goes to origin"
          check={ask.check}
          disabled={acting}
          onConfirm={() => void create(ask.what, true)}
          onCancel={cancelAsk}
        />
      )}
    </form>
  );
}
