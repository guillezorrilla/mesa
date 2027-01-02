import { AGENT_NAMES, DEFAULT_AGENT } from '@mesa/core/browser';
import { Minus, Plus } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Switch } from '@/components/ui/switch';
import { botLabel } from '../../../botName';
import { ModelFields } from '../../../edit/ModelFields';
import { SettingLine, WidenWarning } from '../../../edit/SettingLine';
import type { PageProps } from '../settingsWork';

/** Whether the bot leaves code to workers, what those run on, and how many may run at once. */
export function WorkersPage({ work, draft }: PageProps) {
  const { words, edit } = draft;
  const label = botLabel(work.bot.name);
  // Only its own folder is open to it then, and a new worktree is another.
  const asks = ['ask', 'edits'].includes(words.permissionMode ?? '')
    ? ' With its permissions, it asks you before it writes in a new worktree.'
    : '';
  const atOnce = Number(words.maxWorkers);
  return (
    <>
      <SettingLine
        label="Uses workers for code"
        htmlFor="bot-uses-workers"
        hint={
          words.usesWorkers === 'true'
            ? `${label} hands each code change to a worker and keeps the chat free.`
            : `${label} does code work itself, in a worktree of its own. Mesa refuses it a worker; you can still start one.${asks}`
        }
        waits={draft.waits('usesWorkers')}
        control={
          <Switch
            id="bot-uses-workers"
            checked={words.usesWorkers === 'true'}
            onCheckedChange={(on) => edit({ usesWorkers: String(on) })}
          />
        }
      />
      <SettingLine
        label="Model and effort"
        htmlFor="bot-worker-model"
        hint="They run on the bot's agent."
        waits={draft.waits('workerModel', 'workerEffort')}
        control={
          <ModelFields
            id="bot-worker-model"
            of="workers"
            agent={AGENT_NAMES.find((name) => name === words.agent) ?? DEFAULT_AGENT}
            model={words.workerModel}
            effort={words.workerEffort}
            onModel={({ model }) => edit({ workerModel: model })}
            onEffort={(workerEffort) => edit({ workerEffort })}
          />
        }
      />
      <SettingLine
        label="How many at once"
        waits={draft.waits('maxWorkers')}
        control={
          // biome-ignore lint/a11y/useSemanticElements: a fieldset has a frame and a legend of its own.
          <div
            role="group"
            aria-label="How many at once"
            className="flex h-9 items-center rounded-md border"
          >
            <IconButton
              label="Fewer workers"
              icon={Minus}
              disabled={atOnce === 0}
              onClick={() => edit({ maxWorkers: String(atOnce - 1) })}
            />
            <output className="min-w-16 text-center text-sm tabular-nums">
              {atOnce || 'No limit'}
            </output>
            <IconButton
              label="More workers"
              icon={Plus}
              disabled={atOnce >= 100}
              onClick={() => edit({ maxWorkers: String(atOnce + 1) })}
            />
          </div>
        }
      >
        {draft.widens('maxWorkers') && (
          <WidenWarning
            key={atOnce}
            bot={label}
            title={`${label} may run more workers at once`}
            onAgree={draft.agree}
            onCancel={draft.cancel}
          >
            Each is an agent of its own, at work in{' '}
            {words.onlyProjects === 'true' ? 'its projects' : 'any of your projects'} and counted in
            your usage.
          </WidenWarning>
        )}
      </SettingLine>
    </>
  );
}
