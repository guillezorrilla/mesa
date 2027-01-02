import { AGENT_NAMES, DEFAULT_AGENT } from '@mesa/core/browser';
import { useDefaultAgent } from '@/features/models/useDefaultAgent';
import { ModelFields } from '../../../edit/ModelFields';
import { SettingLine } from '../../../edit/SettingLine';
import type { PageProps } from '../SettingPage';

/** The agent and the model that the bot's own sessions run on. */
export function ModelPage({ draft }: PageProps) {
  const { words, edit } = draft;
  const defaultAgent = useDefaultAgent(words.project);
  const agent = AGENT_NAMES.find((name) => name === words.agent) ?? DEFAULT_AGENT;
  return (
    <SettingLine
      label="Agent, model and effort"
      htmlFor="bot-model"
      hint="Its workers have their own, under Workers."
      waits={draft.waits('agent', 'model', 'effort')}
      control={
        <ModelFields
          id="bot-model"
          of="bot"
          agent={agent}
          defaultAgent={defaultAgent}
          model={words.model}
          effort={words.effort}
          onModel={({ agent: picked, model }) =>
            edit(
              picked === agent
                ? { model }
                : // The models and efforts are the agent's own.
                  { agent: picked, model, effort: '', workerModel: '', workerEffort: '' },
            )
          }
          onEffort={(effort) => edit({ effort })}
        />
      }
    />
  );
}
