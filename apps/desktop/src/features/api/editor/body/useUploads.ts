import type { ApiRequest, ApiUpload } from '@mesa/core/browser';
import { useState } from 'react';
import type { VariableScope } from '../variables/scope';

type Pick = { index?: number; file: File; base64?: string; error?: string };
type Selection = {
  request: ApiRequest;
  variables: VariableScope['collection']['variables'];
  environment: VariableScope['environment'];
  picks: Pick[];
};
export type Uploads = ReturnType<typeof useUploads>;
const limit = 1 << 20;

export function useUploads(
  request: ApiRequest,
  scope: VariableScope,
  onChange: (next: ApiRequest) => void,
) {
  const [selection, set] = useState<Selection>();
  const {
    environment,
    collection: { variables },
  } = scope;
  // A reload can replace a request with the same IDs and filenames.
  const current =
    selection?.request === request &&
    selection.environment === environment &&
    selection.variables === variables;
  if (selection && !current) set(undefined);
  const saved = current ? selection.picks : [];
  const draft = request.bodyDraft;
  // Keep inactive selections local to this draft, out of both confirmation and send.
  const picks = saved.filter(({ index }) =>
    index === undefined ? draft?.mode === 'binary' : draft?.mode === 'form-data',
  );
  const parts = draft?.multipart;

  function change(next: ApiRequest, file?: File, index?: number) {
    const body = next.bodyDraft;
    const kept = saved.filter((pick) => {
      if (file && pick.index === index) return false;
      return pick.index === undefined
        ? draft?.file === body?.file
        : parts?.[pick.index] === body?.multipart?.[pick.index];
    });
    const size = picks.reduce(
      (sum, pick) => sum + (pick.index === index ? 0 : pick.file.size),
      file?.size ?? 0,
    );
    const error =
      size > limit ? 'Choose smaller files. The complete body must fit within 1 MiB.' : undefined;
    const selected = file && { index, file, error };
    if (selected) kept.push(selected);
    set(kept.length ? { request: next, variables, environment, picks: kept } : undefined);
    onChange(next);
    if (!selected || error) return;
    const reader = new FileReader();
    reader.onloadend = () => {
      const base64 = typeof reader.result === 'string' ? reader.result.split(',')[1] : undefined;
      const ready =
        base64 === undefined
          ? { ...selected, error: 'Cannot read the file. Choose it again.' }
          : { ...selected, base64 };
      set((old) => {
        if (!old?.picks.includes(selected)) return old;
        return { ...old, picks: old.picks.map((pick) => (pick === selected ? ready : pick)) };
      });
    };
    reader.readAsDataURL(selected.file);
  }

  const files: ApiUpload[] = [];
  function validate() {
    if (draft?.mode !== 'binary' && draft?.mode !== 'form-data') return;
    const rows =
      draft.mode === 'binary'
        ? [{ index: undefined, key: undefined, name: draft.file }]
        : parts?.flatMap((row, index) =>
            row.enabled && row.file ? [{ index, key: row.key, name: row.value }] : [],
          );
    if (draft.mode === 'form-data' && !parts?.some((row) => row.enabled))
      return 'Enable a form-data field.';
    for (const { index, key, name } of rows ?? []) {
      const pick = picks.find((item) => item.index === index);
      if (!pick || pick.file.name !== name) return 'Choose each file in Body for this send.';
      if (pick.error) return pick.error;
      if (pick.base64 === undefined) return 'Reading file...';
      files.push({ index, key, name, base64: pick.base64 });
    }
  }
  const problem = validate();
  return { change, problem, picks, files, clear: () => set(undefined) };
}
