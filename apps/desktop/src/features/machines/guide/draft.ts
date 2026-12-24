import { readKept, writeKept } from '@/lib/keptValue';
import { CLOUDS, type CloudId } from './clouds';
import { clean, type Field, NO_VALUES, type Values } from './values';

/** Where a person is in the guide. */
export type Draft = { cloud: CloudId; at: number; values: Values };

const KEY = 'mesa.machineGuide';
const KEPT = ['name', 'user', 'project', 'zone'] as const satisfies readonly Field[];

/** The guide as it was left: its cloud, its page and the values, but no address of a machine. */
export function keptDraft(): Draft {
  const fresh: Draft = { cloud: 'google', at: 0, values: NO_VALUES };
  try {
    const kept = JSON.parse(readKept(KEY) ?? '{}') as {
      cloud?: string;
      at?: number;
    } & Partial<Record<Field, unknown>>;
    const cloud = CLOUDS.find((each) => each.id === kept.cloud);
    if (!cloud) return fresh;
    const last = cloud.parts.length + 1;
    return {
      cloud: cloud.id,
      at: Math.min(Math.max(0, Math.trunc(Number(kept.at) || 0)), last),
      values: {
        ...NO_VALUES,
        ...Object.fromEntries(
          KEPT.flatMap((field) =>
            kept[field] ? [[field, clean(field, String(kept[field]))]] : [],
          ),
        ),
      },
    };
  } catch {
    return fresh;
  }
}

export const keepDraft = (draft: Draft | undefined) =>
  writeKept(
    KEY,
    draft && JSON.stringify({ cloud: draft.cloud, at: draft.at, ...draft.values, ip: undefined }),
  );
