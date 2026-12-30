import type { ApiPreset, ApiRequest } from '@mesa/core/browser';
import { ChevronDown, Eye, EyeOff } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Input } from '@/components/ui/input';
import { TableCell, TableRow } from '@/components/ui/table';
import { manualHeaders, withHeaders } from '../body/bodyDraft';
import { PairTable } from '../PairTable';
import { decodePair, encodePair, queryParams, withParams } from '../queryParams';
import { BulkEditPanel } from './BulkEditPanel';
import { generatedHeaders } from './generatedHeaders';
import { applyPreset, currentPreset, defaults } from './presets';

export type Presets = {
  presets?: ApiPreset[];
  savePreset?: (preset: ApiPreset) => void;
  removePreset?: (preset: ApiPreset) => void;
};

export function PairsPanel({
  kind,
  request: original,
  onChange: change,
  openTab,
  presets = [],
  savePreset,
  removePreset,
  inherited,
}: Presets & {
  inherited?: { key: string; source: string };
  kind: ApiPreset['kind'];
  request: ApiRequest;
  onChange: (request: ApiRequest) => void;
  openTab: (name: string) => void;
}) {
  const [show, toggle] = useState(false);
  const [bulk, edit] = useState<boolean>();
  const [name, rename] = useState<string>();
  const headers = kind === 'headers';
  const request = headers ? { ...original, headers: manualHeaders(original) } : original;
  const onChange = (next: ApiRequest) =>
    change(headers ? withHeaders(original, next.headers) : next);
  const auto = headers ? generatedHeaders(request, inherited) : [];
  const options = [...defaults, ...presets].filter((p) => p.kind === kind);
  const title = name?.trim() ?? '';
  const current = currentPreset(request, kind, title);
  const save = () => {
    if (!title || options.some((p) => p.name === title)) return;
    savePreset?.(current);
    rename(undefined);
  };
  if (bulk)
    return (
      <BulkEditPanel kind={kind} request={request} onChange={onChange} close={() => edit(false)} />
    );
  return (
    <>
      <div className="mb-2 flex flex-wrap items-center gap-1">
        <h3 className="font-medium">{headers ? 'Headers' : 'Query params'}</h3>
        {headers && (
          <Button
            type="button"
            size="sm"
            variant="ghost"
            aria-expanded={show}
            className="text-muted-foreground"
            onClick={() => toggle(!show)}
          >
            {show ? <Eye aria-hidden /> : <EyeOff aria-hidden />}
            {show ? 'Hide generated' : `${auto.length} hidden`}
          </Button>
        )}
        <Button
          autoFocus={bulk === false}
          type="button"
          className="ml-auto"
          size="sm"
          variant="ghost"
          onClick={() => edit(true)}
        >
          Bulk Edit
        </Button>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button type="button" size="sm" variant="ghost">
              Presets <ChevronDown aria-hidden />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {options.map((preset) => (
              <DropdownMenuItem
                key={preset.name}
                onSelect={() => onChange(applyPreset(request, preset))}
              >
                {preset.name}
              </DropdownMenuItem>
            ))}
            {removePreset && presets.some((p) => p.kind === kind) && (
              <>
                <DropdownMenuSeparator />
                {presets
                  .filter((p) => p.kind === kind)
                  .map((p) => (
                    <DropdownMenuItem key={p.name} onSelect={() => removePreset(p)}>
                      Remove {p.name}
                    </DropdownMenuItem>
                  ))}
              </>
            )}
            {savePreset && current.rows.length > 0 && (
              <>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => rename('')}>
                  Save current as preset
                </DropdownMenuItem>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      {name !== undefined && (
        <form
          className="mb-2 flex items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            save();
          }}
        >
          <Input
            aria-label="Preset name"
            placeholder="Preset name"
            value={name}
            onChange={(e) => rename(e.target.value)}
          />
          <Button type="button" variant="ghost" size="sm" onClick={() => rename(undefined)}>
            Cancel
          </Button>
          <Button
            type="submit"
            variant="outline"
            size="sm"
            disabled={!title || !current.rows.length || options.some((p) => p.name === title)}
          >
            Save preset
          </Button>
        </form>
      )}
      {headers ? (
        <PairTable
          headers
          rows={request.headers}
          onChange={(headers) => onChange({ ...request, headers })}
          generated={
            show &&
            auto.map((row, i) => (
              <TableRow
                // biome-ignore lint/suspicious/noArrayIndexKey: Duplicate authorization headers are valid.
                key={i}
                className="bg-panel text-muted-foreground"
              >
                <TableCell />
                <TableCell className="truncate">{row.key}</TableCell>
                <TableCell className="truncate">{row.value}</TableCell>
                <TableCell colSpan={2}>
                  {['Body', 'Authorization'].includes(row.source) ? (
                    <Button
                      size="xs"
                      variant="link"
                      type="button"
                      onClick={() => openTab(row.source)}
                    >
                      {row.source}
                    </Button>
                  ) : (
                    row.source
                  )}{' '}
                  {row.state}
                </TableCell>
              </TableRow>
            ))
          }
        />
      ) : (
        <PairTable
          rows={queryParams(request).map(decodePair)}
          onChange={(rows) => onChange(withParams(request, rows.map(encodePair)))}
        />
      )}
    </>
  );
}
