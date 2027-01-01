import type { Bot, ProjectRow } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { said } from '@/components/status/Toast';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { botLabel, botName } from '../botName';
import type { Bots } from '../useBots';
import { MoreProjects } from './MoreProjects';

/** Makes a bot for other projects from what `bot` is, and nothing of what it did or knows. */
export function LikeBotDialog(props: {
  bots: Bots;
  bot: Bot;
  projects: readonly ProjectRow[] | undefined;
}) {
  const { bots, bot } = props;
  const call = useCall();
  const { act, acting } = useAct();
  const [typed, setTyped] = useState('');
  const [project, setProject] = useState(GENERAL_PROJECT);
  const [picks, setOthers] = useState<readonly string[]>([]);
  const [refused, setRefused] = useState<string>();
  const name = botName(typed);
  const general = project === GENERAL_PROJECT;
  const others = general ? [] : picks.filter((each) => each !== project);
  return (
    <ActionDialog
      testId="like-bot-dialog"
      title={`New bot like ${botLabel(bot.name)}`}
      description="Copies its purpose, its settings and its rules, which start off. Its memory, goals, chats, items, who can ask it and its Slack channels stay with it."
      size="medium"
      error={refused}
      submit={{ label: 'Create bot', testId: 'like-bot', disabled: acting || !name }}
      onCancel={() => bots.closeDialog()}
      onSubmit={() =>
        void act(async () => {
          const reply = await call('bots.like', {
            name,
            like: bot.name,
            project: general ? undefined : project,
            others,
          });
          if (!reply.ok) {
            setRefused(reply.error.message);
            return undefined;
          }
          await bots.refresh();
          bots.closeDialog();
          const { skipped } = reply.data;
          const left = skipped.length ? `. Left out ${skipped.join('; ')}` : '';
          return said(`Made ${botLabel(name)}${left}`, reply.data);
        })
      }
    >
      <div className="grid gap-4 sm:grid-cols-2">
        <div className="space-y-2">
          <Label htmlFor="like-bot-name">Name</Label>
          <Input
            id="like-bot-name"
            autoFocus
            value={typed}
            onChange={({ target }) => {
              setTyped(target.value);
              setRefused(undefined);
            }}
          />
        </div>
        <div className="space-y-2">
          <Label htmlFor="like-bot-project">Project</Label>
          <ProjectField
            id="like-bot-project"
            framed
            projects={props.projects}
            general
            value={project}
            onChange={setProject}
          />
        </div>
      </div>
      {!general && (
        <MoreProjects
          project={project}
          projects={(props.projects ?? []).map((each) => each.name)}
          others={others}
          onOthers={setOthers}
        />
      )}
    </ActionDialog>
  );
}
