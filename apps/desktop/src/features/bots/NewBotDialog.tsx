import type { ProjectRow } from '@mesa/core';
import { AGENT_LABELS, GENERAL_PROJECT, startChoices } from '@mesa/core/browser';
import { PencilLine } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Muted } from '@/components/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useAct } from '@/lib/useAct';
import { useCall, useRun } from '@/lib/useCommand';
import { useDebouncedValue } from '@/lib/useDebouncedValue';
import { AvatarButton } from './avatar/AvatarPicker';
import { BotDialogFrame } from './BotDialogFrame';
import { botName, nameFromGoal } from './botName';
import type { Bots } from './useBots';

/** The agent and the model a new bot runs with, as one choice: `claude opus`. */
const RUNS_WITH = [
  ['', 'Default agent'],
  ['claude', AGENT_LABELS.claude],
  ...startChoices('claude').models.map(
    ({ id, label }) => [`claude ${id}`, `${AGENT_LABELS.claude}, ${label}`] as const,
  ),
  ['codex', AGENT_LABELS.codex],
] as const;

/**
 * New bot: where to start from at the left, and the bot that gives at the right, already whole,
 * so there is no second dialog. From scratch needs a goal alone; its name and its animal come
 * from it until the person gives their own.
 */
export function NewBotDialog(props: {
  bots: Bots;
  projects: readonly ProjectRow[] | undefined;
  /** The project in view, where its chat runs unless another is picked. */
  project?: string;
}) {
  const { bots } = props;
  const run = useRun();
  const { act, acting } = useAct();
  const [goal, setGoal] = useState('');
  const [typed, setTyped] = useState('');
  const [picked, setPicked] = useState<string>();
  const [project, setProject] = useState(props.project ?? GENERAL_PROJECT);
  const [runsWith, setRunsWith] = useState('');
  const names = (bots.bots ?? []).map((bot) => bot.name);
  const name = typed.trim() ? botName(typed) : nameFromGoal(goal, names);
  const avatar = useAvatarOf(name, picked);
  const wrong = !name
    ? 'Use at least one letter or digit.'
    : names.includes(name)
      ? `There is a bot named ${name} already.`
      : undefined;
  const close = () => bots.openDialog(undefined);
  const ready = !!goal.trim() && !wrong;
  const create = () =>
    void act(async () => {
      if (!ready) return undefined;
      const [agent, model] = runsWith.split(' ');
      const made = await run('bots.create', {
        name,
        purpose: goal.trim(),
        avatar: picked,
        project: project === GENERAL_PROJECT ? undefined : project,
        agent: agent || undefined,
        model,
      });
      if (!made) return undefined;
      await bots.refresh();
      close();
      void bots.openChat(made.name);
      return undefined;
    });
  return (
    <BotDialogFrame
      testId="new-bot-dialog"
      title="New bot"
      description="Makes a named agent that keeps one chat and its own memory."
      onCancel={close}
      onSubmit={create}
      left={
        <nav aria-label="Start from">
          <button
            type="button"
            aria-current="true"
            className="flex w-full items-center gap-3 rounded-md bg-accent px-3 py-2 text-left font-medium text-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
          >
            <PencilLine aria-hidden className="size-4" /> From scratch
          </button>
        </nav>
      }
      footer={
        <>
          <ProjectField
            projects={props.projects ? [...props.projects] : undefined}
            general
            aria-label="Project"
            value={project}
            onChange={(event) => setProject(event.target.value)}
          />
          <NativeSelect
            aria-label="Agent and model"
            value={runsWith}
            onChange={(event) => setRunsWith(event.target.value)}
          >
            {RUNS_WITH.map(([value, label]) => (
              <NativeSelectOption key={value} value={value}>
                {label}
              </NativeSelectOption>
            ))}
          </NativeSelect>
          <Button type="button" variant="ghost" className="ml-auto" onClick={close}>
            Cancel
          </Button>
          <Button type="submit" data-testid="new-bot-create" disabled={acting || !ready}>
            Create bot
          </Button>
        </>
      }
    >
      <div className="space-y-6">
        <div className="flex items-start gap-5">
          <AvatarButton avatar={avatar} size={64} onPick={setPicked} />
          <div className="min-w-0 flex-1 space-y-2">
            <Label htmlFor="new-bot-name">Name</Label>
            <Input
              id="new-bot-name"
              value={typed}
              placeholder="Fills in from the goal if you leave it empty"
              aria-invalid={!!typed.trim() && !!wrong}
              aria-describedby="new-bot-name-note"
              onChange={(event) => setTyped(event.target.value)}
            />
            <Muted size="xs" id="new-bot-name-note">
              {typed.trim() && wrong ? wrong : goal.trim() || typed.trim() ? `Named ${name}` : ''}
            </Muted>
          </div>
        </div>
        <div className="space-y-2">
          <Label htmlFor="new-bot-goal">Goal</Label>
          <Textarea
            id="new-bot-goal"
            data-testid="new-bot-goal"
            autoFocus
            rows={4}
            value={goal}
            placeholder="What should it look after?"
            onChange={(event) => setGoal(event.target.value)}
            onKeyDown={(event) => {
              if (event.key !== 'Enter' || !event.metaKey) return;
              event.preventDefault();
              event.currentTarget.form?.requestSubmit();
            }}
          />
        </div>
        <Muted>That is all it needs. Tell it the rest in its chat.</Muted>
      </div>
    </BotDialogFrame>
  );
}

/** `picked`, else the avatar the CLI gives a new bot of `name`, the last one until it answers. */
function useAvatarOf(name: string, picked: string | undefined) {
  const call = useCall();
  const settled = useDebouncedValue(name, 200);
  const [own, setOwn] = useState('cat-blue');
  useEffect(() => {
    let superseded = false;
    void call('bots.avatars', { name: settled }).then((reply) => {
      if (reply.ok && reply.data.pick && !superseded) setOwn(reply.data.pick);
    });
    return () => {
      superseded = true;
    };
  }, [call, settled]);
  return picked ?? own;
}
