import type { Result, VaultMoved, VaultTidy } from '@mesa/core';
import { Archive, ListChecks, Undo2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { useCall } from '@/lib/calls/useCommand';
import type { Recorded } from '@/lib/client/spec';
import { useToggleSet } from '@/lib/useToggleSet';

const REASONS: Record<VaultTidy['items'][number]['reason'], string> = {
  superseded: 'Replaced by a newer decision:',
  duplicate: 'Says much the same as a newer note:',
};

const notes = (count: number) => `${count} ${count === 1 ? 'note' : 'notes'}`;

/**
 * Tidy up: the notes `mesa vault tidy` proposes, each with why, for the person to read, pick and
 * archive, and an undo of what was just archived. Nothing is picked at first.
 */
export function VaultTidyPanel(props: {
  onSelect: (path: string) => void;
  /** Lists the vault again once notes moved. */
  onMoved: () => Promise<void>;
}) {
  const call = useCall();
  const [list, setList] = useState<VaultTidy>();
  const [picked, toggle, setPicked] = useToggleSet();
  const [archived, setArchived] = useState<VaultMoved['notes']>([]);
  const [said, setSaid] = useState<{ text: string; failed?: boolean }>();
  const [busy, setBusy] = useState(false);
  const active = useRef(true);
  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
    };
  }, []);
  const look = async () => {
    const result = await call('vault.tidy');
    if (!active.current) return;
    setPicked(new Set());
    setList(result.ok ? result.data : undefined);
    if (!result.ok) setSaid({ text: result.error.message, failed: true });
  };
  const act = async (work: () => Promise<void>) => {
    setBusy(true);
    setSaid(undefined);
    await work();
    if (active.current) setBusy(false);
  };
  const move = (run: () => Promise<Result<Recorded<VaultMoved>>>, back: boolean) =>
    act(async () => {
      const result = await run();
      if (!active.current) return;
      if (!result.ok) {
        setSaid({ text: result.error.message, failed: true });
        return;
      }
      const moved = result.data.notes;
      setArchived(back ? [] : moved);
      setSaid({ text: `${back ? 'Put back' : 'Archived'} ${notes(moved.length)}.` });
      await Promise.all([look(), props.onMoved()]);
    });
  const chosen = list?.items.filter((item) => picked.has(item.path)) ?? [];
  const open = (path: string) => (
    <Button
      data-testid="vault-tidy-open"
      variant="link"
      className="h-auto max-w-full justify-start whitespace-normal break-all p-0 text-left font-mono text-xs"
      onClick={() => props.onSelect(path)}
    >
      {path}
    </Button>
  );
  return (
    <section
      data-testid="vault-tidy-panel"
      aria-label="Tidy up"
      className="space-y-3 rounded-lg border bg-card/40 px-4 py-2.5"
    >
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <h3 className="text-sm font-medium">Tidy up</h3>
        <Muted size="xs" className="mr-auto">
          Find notes a newer one replaced or repeats. You pick what moves to the archive, and
          nothing is deleted.
        </Muted>
        <Button
          data-testid="vault-tidy-look"
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={() => void act(look)}
        >
          <ListChecks aria-hidden /> {list ? 'Look again' : 'Find notes'}
        </Button>
      </div>
      {(said || archived.length > 0) && (
        <div className="flex flex-wrap items-center gap-3 text-sm">
          {said && (
            <p
              role={said.failed ? 'alert' : 'status'}
              className={said.failed ? 'text-destructive' : undefined}
            >
              {said.text}
            </p>
          )}
          {archived.length > 0 && (
            <Button
              data-testid="vault-tidy-undo"
              variant="outline"
              size="sm"
              disabled={busy}
              onClick={() =>
                void move(
                  () => call('vault.restore', { notes: archived.map((note) => note.to) }),
                  true,
                )
              }
            >
              <Undo2 aria-hidden /> Undo the last archive
            </Button>
          )}
        </div>
      )}
      {list?.total === 0 && (
        <p role="status" className="text-sm">
          Nothing to tidy up. No note was replaced or repeated by a newer one.
        </p>
      )}
      {list && list.total > 0 && (
        <>
          <ul className="max-h-80 space-y-3 overflow-auto text-sm">
            {list.items.map((item) => (
              <li key={item.path} data-testid="vault-tidy-item" className="flex items-start gap-2">
                <Checkbox
                  aria-label={`Pick ${item.path}`}
                  className="mt-0.5"
                  disabled={busy}
                  checked={picked.has(item.path)}
                  onCheckedChange={() => toggle(item.path)}
                />
                <div className="min-w-0">
                  {open(item.path)}
                  <p>
                    {REASONS[item.reason]} {open(item.keep)}
                  </p>
                </div>
              </li>
            ))}
          </ul>
          <Button
            data-testid="vault-tidy-archive"
            variant="outline"
            size="sm"
            disabled={busy || chosen.length === 0}
            onClick={() =>
              void move(
                () =>
                  call('vault.archive', {
                    notes: chosen.map((item) => `${item.path}@${item.hash}`),
                  }),
                false,
              )
            }
          >
            <Archive aria-hidden />{' '}
            {chosen.length === 0 ? 'Pick notes to archive' : `Archive ${notes(chosen.length)}`}
          </Button>
        </>
      )}
    </section>
  );
}
