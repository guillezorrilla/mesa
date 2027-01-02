import { AGENT_NAMES, DEFAULT_AGENT } from '@mesa/core/browser';
import { useDefaultAgent } from '@/features/models/useDefaultAgent';
import { ModelFields } from '../../../edit/ModelFields';
import { modelChange } from '../../../edit/modelChange';
import { SettingLine } from '../../../edit/SettingLine';
import type { PageProps } from '../settingsWork';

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
          onModel={(picked) => edit(modelChange(agent, picked))}
          onEffort={(effort) => edit({ effort })}
        />
      }
    />
  );
}
