import { AskAgentItems } from '@/features/models/AskAgentItems';
import { useLogAgent } from './useLogAgent';

export const LogAgentItems = () => (
  <AskAgentItems
    agents={useLogAgent()}
    title="Agent for Cloud logs"
    fallback="Mesa default"
    note="Only Claude can read project code during questions. Follow-ups include earlier messages."
  />
);
