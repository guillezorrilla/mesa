import { existsSync, statSync } from 'node:fs';
import { AGENTS } from '../agents/agents.js';
import type { MesaContext } from '../context.js';
import { loadConfig } from '../profile/config.js';
import { listPricing } from './pricing.js';
import type { UsageRecord } from './records.js';
import { sessionNativeIds, sessionWindow } from './sources.js';
import { type HookStamp, type SourceStamp, usageStore } from './store.js';
import { summarizeUsage } from './summary.js';

/** The profile's usage settings, defaults when it has no config. */
const usageConfig = (ctx: Pick<MesaContext, 'paths'>) =>
  existsSync(ctx.paths.config) ? loadConfig(ctx.paths.config).usage : undefined;

/** List prices with the profile's `usage.prices` overrides. */
export const profilePricing = (ctx: Pick<MesaContext, 'paths'>) =>
  listPricing(usageConfig(ctx)?.prices);

/**
 * Syncs only this profile's sessions into its ledger; removed sessions keep their past usage. The
 * ledger keeps tokens; rows are priced as they are reported, so a price change reaches history.
 */
export function usageService(ctx: MesaContext) {
  const ledger = usageStore(ctx.paths.usage, ctx);
  return {
    /** The ledger's rows as last synced, unknown none: reading them writes nothing. */
    recorded: () => ({
      rows: profilePricing(ctx).priced(ledger.read().rows),
      unknown: [] as { session: string; reason: string }[],
    }),
    list: async (session?: string) => {
      const fresh: UsageRecord[] = [];
      const unknown: { session: string; reason: string }[] = [];
      const cached = ledger.read();
      const scanned: Record<string, SourceStamp> = {};
      const scannedHooks: Record<string, HookStamp> = {};
      const records = ctx.store.readable();
      for (const record of records) {
        if (session && record.id !== session) continue;
        if (record.agent === 'terminal') continue;
        const previous = Object.values(cached.sources).filter(
          (source) => source.session === record.id,
        );
        const { nativeIds, hook, lost } = sessionNativeIds(
          ctx,
          record,
          cached.hooks[record.id] ?? { offset: 0, nativeIds: [], changedIds: [] },
          previous.map((source) => source.nativeSessionId),
        );
        scannedHooks[record.id] = hook;
        if (lost) unknown.push({ session: record.id, reason: 'native session identity changed' });
        if (nativeIds.size === 0) {
          unknown.push({ session: record.id, reason: 'native session id is not available' });
          continue;
        }
        for (const nativeId of nativeIds) {
          const key = `${record.id}:${nativeId}`;
          const prior = cached.sources[key];
          const { transcripts, usage } = AGENTS[record.agent];
          const file =
            prior?.file && existsSync(prior.file) ? prior.file : transcripts?.file(ctx, nativeId);
          if (!file || !usage) {
            unknown.push({ session: record.id, reason: `${record.agent} usage is unavailable` });
            continue;
          }
          try {
            const files = usage.files(file);
            const stats = files.map((source) => statSync(source));
            const stamp: SourceStamp = {
              session: record.id,
              nativeSessionId: nativeId,
              file,
              size: stats.reduce((total, stat) => total + stat.size, 0),
              mtimeMs: Math.max(...stats.map((stat) => stat.mtimeMs)),
              // Raised when a reader counts differently, so sources it stamped are read again.
              reader: 5,
            };
            if (
              prior &&
              prior.file === file &&
              prior.size === stamp.size &&
              prior.mtimeMs === stamp.mtimeMs &&
              prior.reader === stamp.reader
            )
              continue;
            const readings = await usage.read(files, record.id, nativeId);
            const within = sessionWindow(ctx, record);
            fresh.push(...readings.filter((row) => within(row.at)));
            scanned[key] = stamp;
          } catch {
            unknown.push({ session: record.id, reason: 'native usage file could not be read' });
          }
        }
      }
      const config = usageConfig(ctx);
      const rows = listPricing(config?.prices).priced(
        ledger
          .merge(fresh, scanned, scannedHooks)
          .filter((row) => !session || row.session === session),
      );
      const now = ctx.clock();
      const unknownIds = new Set(unknown.map((item) => item.session));
      const summary = summarizeUsage(
        rows,
        now,
        records.filter((record) => unknownIds.has(record.id)),
      );
      const alerts = (
        [
          ['today', config?.dailyAlertUsd ?? 0],
          ['7d', config?.weeklyAlertUsd ?? 0],
          ['month', config?.monthlyAlertUsd ?? 0],
        ] as const
      ).flatMap(([period, thresholdUsd]) => {
        const knownCostUsd = summary.periods[period].estimatedCostUsd;
        return !session && thresholdUsd > 0 && knownCostUsd !== null && knownCostUsd >= thresholdUsd
          ? [{ period, thresholdUsd, knownCostUsd }]
          : [];
      });
      return { rows, unknown, alerts, ...summary };
    },
  };
}
