import { DEFAULT_AGENT } from '@mesa/core/browser';
import { useAskAgent } from '@/features/models/useAskAgent';
import { useAgentOf } from '@/features/models/useDefaultAgent';

/** One choice for both views' questions, queries and sessions; Mesa's default with none. */
export const useLogAgent = () => useAskAgent('logs', useAgentOf(undefined) ?? DEFAULT_AGENT);
