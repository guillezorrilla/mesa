import type { ApiImportAction, ApiWorkspace } from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { type Choices, type Preview, planInput, review } from './review';

export function usePlan(workspace: ApiWorkspace, preview?: Preview[]) {
  const call = useCall();
  const [choices, setChoices] = useState<Choices>({});
  const [result, setResult] = useState<{
    workspace: ApiWorkspace;
    preview: Preview[];
    choices: Choices;
    summary?: ReturnType<typeof review>;
    error?: string;
  }>();
  useEffect(() => {
    if (!preview) return;
    let current = true;
    const input = { workspace, preview, choices };
    async function read(files: Preview[]) {
      const reply = await call('api.plan', planInput(files, workspace, choices));
      if (!current) return;
      if (!reply.ok) return setResult({ ...input, error: reply.error.message });
      try {
        setResult({ ...input, summary: review(files, workspace, reply.data) });
      } catch {
        setResult({ ...input, error: 'Incomplete import plan. Preview again.' });
      }
    }
    void read(preview);
    return () => {
      current = false;
    };
  }, [call, workspace, preview, choices]);
  const plan =
    result && result.workspace === workspace && result.preview === preview ? result : undefined;
  const pending = !!preview && plan?.choices !== choices;
  return {
    pending,
    error: pending ? undefined : plan?.error,
    summary: plan?.summary,
    reset: () => setChoices({}),
    retry: () => setChoices((old) => ({ ...old })),
    pick: (id: string, action: ApiImportAction) =>
      setChoices((old) => ({ ...old, choices: { ...old.choices, [id]: action } })),
    setAll: (all: ApiImportAction) => setChoices({ all }),
  };
}
