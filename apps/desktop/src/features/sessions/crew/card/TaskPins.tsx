import type { Task } from '@mesa/core';
import { Pin, PinOff, RefreshCw } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { TextLink } from '@/components/controls/TextLink';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Notice } from '@/components/status/Notice';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { useTaskPins } from './useTaskPins';

export function TaskPins({ task }: { task: Task }) {
  const { open, toggle, data, choices, busy, error, update, openNote } = useTaskPins(task.id);
  const count = data?.pins.length ?? task.pins?.length ?? 0;
  return (
    <div className="ml-6.5 grid min-w-0 gap-2 text-xs">
      <Button variant="ghost" className="w-fit" size="xs" aria-expanded={open} onClick={toggle}>
        <Pin aria-hidden /> Decisions{count > 0 && ` (${count})`}
      </Button>
      {open && busy && <Muted size="xs">Reading decisions</Muted>}
      {open && !busy && (
        <div className="grid min-w-0 gap-2">
          <div className="flex items-center justify-between">
            <Muted size="xs">{data?.project} · Private to this task</Muted>
            <IconButton
              icon={RefreshCw}
              size="icon-xs"
              label="Refresh decisions"
              disabled={busy}
              onClick={() => update({})}
            />
          </div>
          {data?.pins.map(({ path, text, warning }) => (
            <div key={path} className="grid min-w-0 gap-1 border-l-2 pl-2 [overflow-wrap:anywhere]">
              <div className="flex items-center justify-between gap-1">
                <TextLink href={path} onOpen={() => void openNote(path)}>
                  {path}
                </TextLink>
                <IconButton
                  icon={PinOff}
                  size="icon-xs"
                  label={`Unpin ${path}`}
                  disabled={busy}
                  onClick={() => update({ unpin: path })}
                />
              </div>
              {warning ? (
                <Notice tone="warning" title={warning} />
              ) : (
                <p className="whitespace-pre-wrap">{text}</p>
              )}
            </div>
          ))}
          {data && choices && (
            <NativeSelect
              size="sm"
              aria-label="Pin a project decision"
              disabled={busy || !choices.length}
              value=""
              onChange={(e) => update({ pin: e.target.value })}
            >
              <option value="" disabled>
                {choices.length ? 'Pin a project decision' : 'No more project decisions'}
              </option>
              {choices.map(({ path }) => (
                <option key={path} value={path}>
                  {path.split('/').at(-1)}
                </option>
              ))}
            </NativeSelect>
          )}
          <ErrorLine>{error}</ErrorLine>
          <Muted size="xs">
            Pin up to five decisions. Workers read them on start, handoff or swap. Refresh after
            compaction needs a provider signal. Sessions that receive pins cannot be shared.
          </Muted>
        </div>
      )}
    </div>
  );
}
