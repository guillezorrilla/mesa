import { AGENT_NAMES, DEFAULT_AGENT } from '@mesa/core/browser';
import { Minus, Plus } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { botLabel } from '../../botName';
import { ModelFields } from '../../edit/ModelFields';
import { SettingLine, WidenWarning } from '../../edit/SettingLine';
import type { PageProps } from './SettingPage';

/** What the bot's workers run on, and how many may run at once. */
export function WorkersPage({ work, draft }: PageProps) {
  const { words, edit } = draft;
  const label = botLabel(work.bot.name);
  const atOnce = Number(words.maxWorkers);
  return (
    <>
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
