import type { ProjectRow } from '@mesa/core';
import type { ApiAsk, ApiAsked, ApiRequest, ApiResponse } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useOpenFile } from '@/features/files/useOpenFile';
import { useCall } from '@/lib/calls/useCommand';
import type { OpenEvidence } from '../../ask/useEvidence';
import { initialSettings } from '../settings';
import type { Source } from './useChecks';

export type Repository = {
  projects: ProjectRow[];
  request: ApiRequest;
  source?: Source;
  onFile: OpenEvidence;
  question?: string;
  disabled?: boolean;
  ask: (project: string, question: string) => void;
};

/** Read only the operation and its status evidence. No body, uploads, headers or scripts. */
export function useRepositoryTests(repository?: Repository, response?: ApiResponse) {
  const call = useCall();
  const openFile = useOpenFile();
  const [picked, pick] = useState<string>();
  const [pending, start] = useTransition();
  const [reply, setReply] = useState<{
    key: string;
    coverage?: ApiAsked['coverage'];
    error?: string;
  }>();
  if (!repository) return;
  const { projects, source, request, onFile } = repository;
  const visible = projects.filter((row) => !row.hidden);
  const selected = visible.find((row) => row.name === (picked ?? source?.project));
  const project = selected?.name ?? '';
  const linked = project === source?.project ? source : undefined;
  const checkout = linked?.checkout;
  const ask: ApiAsk = {
    kind: 'tests',
    contract: linked?.file,
    request: {
      id: request.id,
      name: '',
      method: request.method,
      url: request.url.replace(/[?#].*$/, ''),
      checks: request.checks?.filter((check) => check.kind === 'status'),
      folder: '',
      body: '',
      headers: [],
      description: '',
      settings: initialSettings,
    },
    response: response && {
      status: response.status,
      outcomes: response.outcomes?.map(({ label, passed }) => ({
        label,
        passed,
        expected: '',
        actual: '',
      })),
      body: '',
      headers: [],
      elapsedMs: response.elapsedMs,
      bytes: response.bytes,
    },
  };
  const key = JSON.stringify({ project, checkout, ask });
  const result = selected?.exists && reply?.key === key && !pending ? reply : undefined;
  return {
    project: { projects: visible, value: project, onChange: pick },
    checkout,
    pending,
    find: selected?.exists
      ? () =>
          start(async () => {
            const read = await call('api.investigate', { project, checkout, ask });
            setReply(
              read.ok ? { key, coverage: read.data.coverage } : { key, error: read.error.message },
            );
          })
      : undefined,
    result,
    disabled: repository.disabled,
    question: repository.question ?? '',
    write: (text: string) => repository.ask(project, text),
    open: (path: string, line: number) =>
      void openFile(
        project,
        { path, line, checkout: result?.coverage?.checkout ?? checkout },
        {},
        (file) => onFile(project, file),
      ),
  };
}
