import type { DoctorReport, InboxFix, InboxItem } from '@mesa/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useToast, warningOf } from '@/components/status/Toast';
import { hooksReady } from '@/features/hooks/hookAgents';
import { codexReviewMessage, useUpdateHooks } from '@/features/hooks/useUpdateHooks';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand, useRun } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';

/**
 * The notices, read again every minute, when the menu or a session opens and after each Doctor
 * report, and what is done to them: marked read, cleared, fixed, or their asker allowed. The notice
 * of the session open in the window is marked read by itself.
 */
export function useInbox(props: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  doctor?: DoctorReport;
  session?: string;
  onRecheck: () => Promise<void>;
}) {
  const inbox = useCommand('notifications.list');
  const run = useRun();
  const call = useCall();
  const update = useUpdateHooks();
  const [updating, setUpdating] = useState(false);
  const toast = useToast();
  const { acting, act } = useAct();
  const items = inbox.data ?? [];
  const unread = items.filter((item) => !item.read);
  // Opening the menu, a session, or a new Doctor report asks for a fresh list.
  const reread = useEffectEvent(() => void inbox.refresh());
  useEffect(() => {
    if (props.open || props.doctor || props.session) reread();
  }, [props.open, props.doctor, props.session]);
  useEvery(inbox.refresh, 60_000);
  const mark = async (
    name: 'notifications.read' | 'notifications.clear',
    list: InboxItem[],
    background = false,
  ) => {
    // ponytail: one call per item; the CLI marks one id at a time.
    for (const item of list) {
      const result = await call(name, { id: item.id });
      if (result.ok) continue;
      // A background read can race a newer turn of the session, which replaces its notice: the
      // notice is gone, which is no error.
      if (!background || result.error.code !== 'not_found') toast(result.error.message);
      break;
    }
    await inbox.refresh();
  };
  // Each notice is marked once: a read that fails is not retried on every refresh.
  const marked = useRef(new Set<string>());
  const markSeen = useEffectEvent((list: readonly InboxItem[], session: string | undefined) => {
    const unmarked = list.filter(
      ({ id, read, target }) =>
        !read && target.kind === 'session' && target.id === session && !marked.current.has(id),
    );
    for (const item of unmarked) marked.current.add(item.id);
    if (unmarked.length) void mark('notifications.read', unmarked, true);
  });
  // Each fresh list is checked once.
  useEffect(() => markSeen(inbox.data ?? [], props.session), [inbox.data, props.session]);
  const markAll = () => run('notifications.readAll').then(inbox.refresh);
  const recheck = async () => {
    await props.onRecheck();
    await inbox.refresh();
  };
  const preview = async () => {
    props.onOpenChange(false);
    setUpdating(true);
    return undefined;
  };
  const installHooks = async () => {
    // The notice may predate a CLI change or describe an old MCP entry as an install.
    const status = await run('hooks.status');
    if (!status) return undefined;
    if (status.needsUpdate) return preview();
    if (hooksReady(status)) {
      await recheck();
      return undefined;
    }
    const updated = await update();
    return updated && { data: updated.result, note: updated.codexReview };
  };
  /** What each fix runs: every kind named, so a new one cannot fall through to another's. */
  const fixes: Record<
    InboxFix,
    () => Promise<{ data: { warning?: string }; note?: string } | undefined>
  > = {
    'hooks install': installHooks,
    'hooks update': preview,
    'vault init': async () => {
      const data = await run('vault.init');
      return data && { data };
    },
  };
  const fix = (command: InboxFix) =>
    act(async () => {
      const result = await fixes[command]();
      if (!result) return undefined;
      if (result.note) {
        const note = codexReviewMessage(result.note);
        toast(note.text, note.tone);
      }
      await recheck();
      return warningOf(result.data);
    });
  const allow = (member: string) =>
    act(async () => {
      await run('slack.askers.add', { member });
      await inbox.refresh();
      return undefined;
    });
  return {
    inbox,
    items,
    unread,
    acting,
    mark,
    markAll,
    fix,
    allow,
    updating,
    setUpdating,
    recheck,
  };
}
