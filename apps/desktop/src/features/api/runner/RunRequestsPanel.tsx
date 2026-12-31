import { counted } from '@mesa/core/browser';
import { ChevronDown, ChevronUp } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { methodColor } from '../editor/methodColor';
import { rulesOf } from './rules';
import type { CollectionRun } from './useCollectionRun';

export function RunRequestsPanel({ run: s }: { run: CollectionRun }) {
  return (
    <>
      <div className="flex flex-wrap items-end gap-3">
        <Label
          htmlFor="api-run-scope"
          className="grid min-w-36 flex-1 grid-cols-[minmax(0,1fr)] gap-1"
        >
          Run scope
          <NativeSelect
            id="api-run-scope"
            aria-label="Run scope"
            value={s.folder}
            onChange={(e) => s.setFolder(e.target.value)}
          >
            <option value="">Entire collection</option>
            {s.folders.map((path) => (
              <option key={path} value={path}>
                {path}
              </option>
            ))}
          </NativeSelect>
        </Label>
        <Label htmlFor="api-run-timeout" className="grid gap-1">
          Run timeout (ms)
          <Input
            id="api-run-timeout"
            type="number"
            required
            min={1}
            max={300000}
            value={s.timeout}
            onChange={(e) => s.setTimeoutMs(e.target.value)}
          />
        </Label>
        <Label htmlFor="api-run-bail" className="flex h-9 items-center gap-2">
          <Checkbox
            id="api-run-bail"
            aria-label="Stop on failure"
            checked={s.bail}
            onCheckedChange={(v) => s.setBail(v === true)}
          />
          Stop on failure
        </Label>
      </div>
      <div className="grid gap-2">
        <div className="flex items-center justify-between gap-3">
          <Label htmlFor="api-run-all" className="flex items-center gap-2 pl-2 font-medium">
            <Checkbox
              id="api-run-all"
              aria-label="Select all requests"
              checked={
                s.selected.length === s.scoped.length || (s.selected.length > 0 && 'indeterminate')
              }
              onCheckedChange={(on) => s.pick(s.scoped, on === true)}
            />
            Requests in order
          </Label>
          <span className="text-xs text-muted-foreground tabular-nums">
            {s.selected.length} of {s.scoped.length} selected
          </span>
        </div>
        <ol className="max-h-72 overflow-auto">
          {s.scoped.map((request, i) => (
            <li
              className="flex flex-wrap items-center gap-2 rounded-md px-2 py-0.5 text-[13px] hover:bg-panel focus-within:bg-panel"
              key={request.id}
            >
              <Checkbox
                aria-label={`Run ${request.name}`}
                checked={s.selected.includes(request)}
                onCheckedChange={(on) => s.pick([request], on === true)}
              />
              <span className={`font-mono font-semibold text-xs ${methodColor(request.method)}`}>
                {request.client?.kind ?? request.method}
              </span>
              <span className="min-w-24 flex-1 truncate" title={request.url}>
                {request.folder && <span className="text-muted-foreground">{request.folder}/</span>}
                {request.name}
              </span>
              <span className="text-muted-foreground text-xs">
                {counted(request.checks?.length ?? 0, 'check')}
              </span>
              {request.runnerHooks?.output ? (
                <span className="min-w-0 wrap-anywhere text-xs">
                  {[request.runnerHooks.output, ...(request.runnerHooks.saves ?? [])]
                    .map((b) => `Capture ${b.source} as ${b.name}`)
                    .join(', ')}
                </span>
              ) : (
                <Input
                  className="h-7 w-28 font-mono text-xs"
                  placeholder="/id"
                  aria-label={`Capture JSON path from ${request.name}`}
                  value={Object.hasOwn(s.captures, request.id) ? s.captures[request.id] : ''}
                  onChange={(e) => s.setCaptures({ ...s.captures, [request.id]: e.target.value })}
                />
              )}
              <IconButton
                icon={ChevronUp}
                label={`Move ${request.name} up`}
                disabled={i === 0}
                onClick={() => s.move(i, -1)}
              />
              <IconButton
                icon={ChevronDown}
                label={`Move ${request.name} down`}
                disabled={i === s.scoped.length - 1}
                onClick={() => s.move(i, 1)}
              />
              {request.runnerHooks && !request.runnerHooks.blocked && (
                <span className="basis-full wrap-anywhere pl-7 text-muted-foreground text-xs">
                  {[
                    request.runnerHooks.input &&
                      `Map column ${request.runnerHooks.input.source} to ${request.runnerHooks.input.name}`,
                    request.runnerHooks.output && 'Captures last for this run',
                    request.runnerHooks.waitMs && `Wait ${request.runnerHooks.waitMs} ms`,
                    request.runnerHooks.showStatus && 'Show HTTP status',
                    ...rulesOf(request.runnerHooks),
                  ]
                    .filter(Boolean)
                    .join(' / ')}
                </span>
              )}
            </li>
          ))}
        </ol>
        <p className="text-xs text-muted-foreground">
          Enter a JSON path like /id to use its value as {'{{previous}}'} in the next selected
          request.
        </p>
      </div>
    </>
  );
}
