import type { ApiRun } from '@mesa/core/browser';
import { useState } from 'react';

type Format = NonNullable<ApiRun['dataset']>['format'];

/** The rows of a run, typed or read from a local file. Rust checks the content before sending. */
export function useDataset(fail: (message: string) => void) {
  const [text, setText] = useState('');
  const [format, setFormat] = useState<Format>('csv');
  const [file, setFile] = useState<File>();

  async function load(picked: File) {
    const kind = /\.(csv|json)$/i.exec(picked.name)?.[1]?.toLowerCase();
    if (!kind) return fail('Choose a .csv or .json file.');
    if (!picked.size || picked.size > 8 << 20)
      return fail('Choose a nonempty data file up to 8 MiB.');
    try {
      const read = new TextDecoder('utf-8', { fatal: true }).decode(await picked.arrayBuffer());
      setText(read);
      setFormat(kind === 'json' ? 'json' : 'csv');
      setFile(picked);
      fail('');
    } catch {
      fail('Could not read this file as UTF-8.');
    }
  }

  return {
    text,
    setText: (next: string) => {
      setText(next);
      // The words no longer match the file they came from.
      setFile(undefined);
    },
    format,
    setFormat,
    file,
    load,
  };
}

export type Dataset = ReturnType<typeof useDataset>;
