import type { ApiRun } from '@mesa/core/browser';
import { useRef, useState } from 'react';
import { readBase64 } from '../readBase64';

type Format = NonNullable<ApiRun['dataset']>['format'];

/** The rows of a run, typed or read from a local file. Rust checks the content before sending. */
export function useDataset(fail: (message: string) => void) {
  const [text, setText] = useState('');
  const [format, setFormat] = useState<Format>('csv');
  const [file, setFile] = useState<File>();

  const [status, setStatus] = useState<'ready' | 'loading' | 'invalid'>('ready');
  const revision = useRef(0);

  function edit() {
    revision.current++;
    setStatus('ready');
    fail('');
  }

  async function load(picked: File) {
    const current = ++revision.current;
    function reject(message: string) {
      setStatus('invalid');
      fail(message);
    }
    const kind = /\.(csv|json|ndjson|jsonl|xlsx)$/i.exec(picked.name)?.[1]?.toLowerCase();
    if (!kind) return reject('Choose a .csv, .json, .ndjson, .jsonl or .xlsx file.');
    if (!picked.size || picked.size > 8 << 20)
      return reject('Choose a nonempty data file up to 8 MiB.');
    setStatus('loading');
    fail('');
    try {
      const read =
        kind === 'xlsx'
          ? await readBase64(picked)
          : new TextDecoder('utf-8', { fatal: true }).decode(await picked.arrayBuffer());
      if (current !== revision.current) return;
      if (!read.trim()) return reject('The dataset is empty. Choose another file or enter rows.');
      setText(read);
      setFormat(kind === 'jsonl' ? 'ndjson' : (kind as Format));
      setFile(picked);
      setStatus('ready');
    } catch {
      if (current === revision.current)
        reject('Could not read this file. Use UTF-8 text or an Excel workbook.');
    }
  }

  return {
    status,
    text,
    setText: (next: string) => {
      edit();
      setText(next);
      // The words no longer match the file they came from.
      setFile(undefined);
    },
    format,
    setFormat: (next: Format) => {
      if (status === 'loading') edit();
      // A workbook is no text to go on editing.
      if (format === 'xlsx' && next !== 'xlsx') {
        setText('');
        setFile(undefined);
      }
      setFormat(next);
    },
    file,
    load,
  };
}

export type Dataset = ReturnType<typeof useDataset>;
