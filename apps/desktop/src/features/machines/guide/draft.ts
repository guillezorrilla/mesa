import { readKept, writeKept } from '@/lib/keptValue';
import { CLOUDS, type CloudId } from './clouds';
import { clean, NO_VALUES, type Values } from './values';

/** Where a person is in the guide. */
export type Draft = { cloud: CloudId; at: number; values: Values };

const KEY = 'mesa.machineGuide';

/** The guide as it was left: its cloud, its page and the name; the other values are not kept. */
export function keptDraft(): Draft {
  const fresh: Draft = { cloud: 'google', at: 0, values: NO_VALUES };
  try {
    const kept = JSON.parse(readKept(KEY) ?? '{}') as {
      cloud?: string;
      at?: number;
      name?: string;
    };
    const cloud = CLOUDS.find((each) => each.id === kept.cloud);
    if (!cloud) return fresh;
    const last = cloud.parts.length + 1;
    return {
      cloud: cloud.id,
      at: Math.min(Math.max(0, Math.trunc(Number(kept.at) || 0)), last),
      values: { ...NO_VALUES, name: clean('name', String(kept.name ?? '')) },
    };
  } catch {
    return fresh;
  }
}

export const keepDraft = (draft: Draft | undefined) =>
  writeKept(
    KEY,
    draft && JSON.stringify({ cloud: draft.cloud, at: draft.at, name: draft.values.name }),
  );
