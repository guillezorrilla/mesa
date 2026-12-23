import type { ShareConnected, ShareGuide, ShareProvider } from '@mesa/core';
import { useState } from 'react';
import type { BucketChoice } from '@/lib/client/share';
import { type CommandError, useCall } from '@/lib/useCommand';

export type Step = 'provider' | 'which' | 'name' | 'make' | 'paste' | 'done';

/** Where the setup starts: from nothing, or at one part of a bucket that is set up. */
export type Start = {
  provider?: ShareProvider | 'other';
  /** The company's bucket: only a key for it is made. */
  theirs?: boolean;
  /** Set up for everyone in a company, by whoever looks after Mesa there. */
  company?: boolean;
  choice?: Omit<BucketChoice, 'provider'>;
};
type Options = Required<Pick<BucketChoice, 'bucket' | 'place' | 'folder' | 'days' | 'key'>>;
export type Refusal = { message: string; field?: string };
export type Wrong = {
  title: string;
  fix?: string;
  reason?: string;
  page?: string;
  /** The step that mends it. */
  back?: () => void;
};

const EMPTY: Options = {
  bucket: '',
  place: '',
  folder: 'mesa-shares',
  days: '8',
  key: 'mesa-shares',
};

const word = (error: CommandError, key: string) => {
  const value = (error.details as Record<string, unknown> | undefined)?.[key];
  return typeof value === 'string' && value ? value : undefined;
};

/**
 * Setting up an own bucket, step by step: what was chosen, the provider's guide for it, and the
 * paste that ends it. x
 */
export function useBucketSetup(start: Start = {}) {
  const call = useCall();
  const [provider, setProvider] = useState<ShareProvider | 'other'>(start.provider ?? 'aws');
  const [make, setMake] = useState<ShareGuide['make']>(start.choice?.make ?? 'new');
  const [options, setOptions] = useState<Options>({ ...EMPTY, ...start.choice });
  const [keepOld, setKeepOld] = useState(false);
  const [step, setStep] = useState<Step>(start.choice ? 'name' : 'provider');
  const [page, setPage] = useState(0);
  const [guide, setGuide] = useState<ShareGuide>();
  const [refusal, setRefusal] = useState<Refusal>();
  const [paste, setPaste] = useState('');
  const [wrong, setWrong] = useState<Wrong>();
  const [connected, setConnected] = useState<ShareConnected>();
  const [busy, setBusy] = useState(false);

  /** A guide with `choice` over what is chosen; none when something in it is refused. */
  const ask = async (choice: Partial<BucketChoice>) => {
    if (provider === 'other') return undefined;
    setBusy(true);
    setRefusal(undefined);
    const answer = await call('share.store.guide', { provider, make, ...choice });
    setBusy(false);
    if (answer.ok) setGuide(answer.data);
    else setRefusal({ message: answer.error.message, field: word(answer.error, 'field') });
    return answer.ok ? answer.data : undefined;
  };
  const chosen = {
    ...options,
    bucket: options.bucket.trim(),
    // Empty where the bucket already is somewhere, and where the provider decides.
    place: options.place || undefined,
    keepOld: make === 'have' && keepOld,
  };
  const change = (next: Partial<Options>) => {
    setRefusal(undefined);
    setOptions({ ...options, ...next });
  };
  const go = (to: Step, at = 0) => {
    setWrong(undefined);
    setRefusal(undefined);
    setPage(at);
    setStep(to);
  };

  return {
    company: start.company,
    provider,
    make,
    options,
    keepOld,
    step,
    page,
    guide,
    refusal,
    paste,
    wrong,
    connected,
    busy,
    setKeepOld,
    setMake,
    setProvider,
    change,
    go,
    setPaste: (text: string) => {
      setWrong(undefined);
      setPaste(text);
    },
    /** The name step, filled in with the provider's own good values. */
    fill: async () => {
      const filled = await ask({ make: 'new' });
      if (!filled) return;
      const { bucket, place, folder, days, key } = filled.options;
      const has = make === 'new' ? bucket : '';
      const where = make === 'new' || provider === 'r2' ? place : '';
      setOptions({ bucket: has, place: where, folder, days: String(days ?? 8), key });
      go('name');
    },
    /** What to do, for what was chosen. */
    plan: async () => {
      if (await ask(chosen)) go('make');
    },
    connect: async () => {
      if (provider === 'other') return;
      setBusy(true);
      setWrong(undefined);
      const answer = await call('share.store.connect', {
        choice: { provider, make, ...chosen },
        paste,
      });
      setBusy(false);
      if (answer.ok) {
        setPaste('');
        setConnected(answer.data);
        setStep('done');
        return;
      }
      const { error } = answer;
      const id = word(error, 'step');
      const at = guide?.steps.findIndex((known) => known.id === id) ?? -1;
      setWrong({
        title: word(error, 'title') ?? error.message,
        fix: word(error, 'fix'),
        reason: word(error, 'reason'),
        page: word(error, 'page'),
        back: at >= 0 ? () => go('make', at) : id ? () => go('make') : undefined,
      });
    },
  };
}

export type BucketSetupState = ReturnType<typeof useBucketSetup>;
