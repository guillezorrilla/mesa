import { AskAgentItems } from '@/features/models/AskAgentItems';
import type { AskAgent } from '@/features/models/useAskAgent';

export const ReviewAgentItems = (props: { agents: AskAgent }) => (
  <AskAgentItems
    agents={props.agents}
    title="Agent for your questions"
    fallback="Project default"
    note="It gets the lines and the code around them, and can only answer."
  />
);
