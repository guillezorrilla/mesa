import { readKept, writeKept } from '@/lib/keptValue';
import { CLOUDS, type CloudId } from './clouds';
import { clean, NOTHING, type Typed } from './values';

/** Where a person is in the guide. */
export type Draft = { cloud: CloudId; at: number; values: Typed };

const KEY = 'mesa.machineGuide';

/** The guide as it was left: its cloud, its page and the values, but no address of a machine. */
export function keptDraft(): Draft | undefined {
  try {
    const kept = JSON.parse(readKept(KEY) ?? '{}') as {
      cloud?: string;
      at?: number;
      name?: unknown;
    };
    const cloud = CLOUDS.find((each) => each.id === kept.cloud);
    if (!cloud) return undefined;
    const last = cloud.parts.length + 1;
    return {
      cloud: cloud.id,
      at: Math.min(Math.max(1, Math.trunc(Number(kept.at) || 1)), last),
      values: { ...NOTHING, name: clean('name', String(kept.name ?? '')) },
    };
  } catch {
    return undefined;
  }
}

/** The guide of `cloud`: where it was left, or its first page with the values given for another cloud. */
export function draftFor(cloud: CloudId): Draft {
  const kept = keptDraft();
  return kept?.cloud === cloud ? kept : { cloud, at: 1, values: kept?.values ?? NOTHING };
}

export const keepDraft = (draft: Draft | undefined) =>
  writeKept(
    KEY,
    draft && JSON.stringify({ cloud: draft.cloud, at: draft.at, name: draft.values.name }),
  );
