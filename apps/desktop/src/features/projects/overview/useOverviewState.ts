import { useState } from 'react';
import type { RunsWith } from '@/features/models/modelItems';

/** The Overview tab's view state, held by the project screen so it outlasts a tab switch. */
export type OverviewState = ReturnType<typeof useOverviewState>;

/**
 * The composer's open state, where a session starts, the agent and model picked (the project's own
 * while empty), the other projects it also
 * works in, its advisor, and whether native history shows.
 */
export function useOverviewState() {
  const [location, setLocation] = useState<'main' | 'worktree'>('main');
  const [composerOpen, setComposerOpen] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [additional, setAdditional] = useState<string[]>([]);
  /** The advisor picked for this session: its project's while empty. */
  const [advisor, setAdvisor] = useState('');
  const [advisorChecks, setAdvisorChecks] = useState('');
  const [runsWith, setRunsWith] = useState<RunsWith>({ agent: '', model: '' });
  return {
    location,
    setLocation,
    composerOpen,
    setComposerOpen,
    historyOpen,
    setHistoryOpen,
    runsWith,
    setRunsWith,
    additional,
    setAdditional,
    advisor,
    setAdvisor,
    advisorChecks,
    setAdvisorChecks,
  };
}
