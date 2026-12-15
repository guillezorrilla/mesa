import { existsSync } from 'node:fs';
import type { MesaContext } from '../context.js';
import { localDay } from '../lib/time.js';
import type { RecordKind } from '../receipts/policy.js';
import { listReceipts } from '../receipts/store.js';
import type { SessionRecord } from '../sessions/record/record.js';
import type { SessionState } from '../sessions/record/states.js';
import type { UsageTotals } from './records.js';
import type { usageService } from './service.js';
import { usageTotals } from './summary.js';

/**
 * A read-only seven-local-day view; receipts link to exact notes, while usage stays outside the
 * vault. `synced: false` reads usage as last synced instead of syncing the ledger first (the phone).
 */
export function rewindService(ctx: MesaContext, usage: ReturnType<typeof usageService>) {
  return {
    week: async ({ synced = true }: { synced?: boolean } = {}) => {
      const now = ctx.clock();
      const start = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 6);
      const within = (at: string) => {
        const time = Date.parse(at);
        return time >= start.getTime() && time <= now.getTime();
      };
      const vault = ctx.vaultOf();
      const vaultAvailable = existsSync(vault);
      const notes = vaultAvailable
        ? listReceipts(vault, Number.POSITIVE_INFINITY).flatMap((entry) => {
            const kind = entry.receipt.kind;
            return entry.receipt.profile === ctx.profile && kind && within(entry.receipt.started)
              ? [
                  {
                    id: entry.receipt.id,
                    kind,
                    at: entry.receipt.started,
                    summary: entry.summary,
                    path: entry.path,
                  },
                ]
              : [];
          })
        : [];
      const records = ctx.store.readable();
      const sessions = records
        .filter((record) => record.endedAt && within(record.endedAt))
        .map((record) => ({
          id: record.id,
          name: record.name ?? record.id,
          project: record.project,
          agent: record.agent,
          endedAt: record.endedAt as string,
          state: record.lastState.state,
        }))
        .sort((a, b) => b.endedAt.localeCompare(a.endedAt));
      const readings = synced ? await usage.list() : usage.recorded();
      const recent = new Set(
        records
          .filter(
            (record) =>
              Date.parse(record.startedAt) <= now.getTime() &&
              (!record.endedAt || Date.parse(record.endedAt) > start.getTime()),
          )
          .map((record) => record.id),
      );
      const unknown = readings.unknown.filter((item) => recent.has(item.session));
      return {
        from: localDay(start),
        through: localDay(now),
        timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
        notes,
        sessions,
        usage: usageTotals(
          readings.rows.filter((row) => within(row.at)),
          unknown.map((item) => item.session),
        ),
        missing: [
          ...(!vaultAvailable ? ['Vault is not initialized'] : []),
          ...unknown.map((item) => `${item.session}: ${item.reason}`),
        ],
      };
    },
  };
}

/** The week `mesa usage rewind` answers: its receipts' notes, the sessions that ended, and usage. */
export type WeeklyRewind = {
  from: string;
  through: string;
  timezone: string;
  notes: { id: string; kind: RecordKind; at: string; summary: string; path: string }[];
  sessions: {
    id: string;
    name: string;
    project: string;
    agent: SessionRecord['agent'];
    endedAt: string;
    state: SessionState;
  }[];
  usage: UsageTotals;
  missing: string[];
};
