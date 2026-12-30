import type { ApiPair } from '@mesa/core/browser';
import { Eye, EyeOff, X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';

const blank: ApiPair = { key: '', value: '', description: '', enabled: true };
const fields = { key: 'Key', value: 'Value', description: 'Description' };

export function PairTable({
  rows,
  onChange,
  query = false,
  maskValues = false,
}: {
  rows: ApiPair[];
  onChange: (rows: ApiPair[]) => void;
  query?: boolean;
  maskValues?: boolean;
}) {
  const [visible, setVisible] = useState(false);
  const columns = query ? (['key', 'value'] as const) : (['key', 'value', 'description'] as const);
  return (
    <div className="overflow-hidden rounded-lg border">
      <Table className="table-fixed text-[13px]">
        <TableHeader className="bg-panel">
          <TableRow>
            {!query && (
              <TableHead className="w-9">
                <span className="sr-only">Enabled</span>
              </TableHead>
            )}
            {columns.map((field) => (
              <TableHead key={field} className="h-8 text-muted-foreground">
                {fields[field]}
                {maskValues && field === 'value' && (
                  <IconButton
                    label={visible ? 'Hide values' : 'Reveal values'}
                    icon={visible ? EyeOff : Eye}
                    size="icon-xs"
                    className="ml-1"
                    onClick={() => setVisible(!visible)}
                  />
                )}
              </TableHead>
            ))}
            <TableHead className="w-9">
              <span className="sr-only">Remove</span>
            </TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {[...rows, blank].map((row, i) => {
            const update = (patch: Partial<ApiPair>) => {
              const next = rows.slice();
              next[i] = { ...row, ...patch };
              onChange(next);
            };
            const existing = i < rows.length;
            return (
              <TableRow
                // biome-ignore lint/suspicious/noArrayIndexKey: Keys are editable and can repeat.
                key={i}
                className={
                  row.enabled
                    ? 'focus-within:bg-panel'
                    : 'text-muted-foreground focus-within:bg-panel'
                }
              >
                {!query && (
                  <TableCell className="p-0 text-center">
                    {existing && (
                      <Checkbox
                        aria-label={`Enable ${row.key || 'row'} ${i + 1}`}
                        checked={row.enabled}
                        onCheckedChange={(checked) => update({ enabled: checked === true })}
                      />
                    )}
                  </TableCell>
                )}
                {columns.map((field) => (
                  <TableCell key={field} className="p-0 [&+td:not(:last-child)]:border-l">
                    <Input
                      type={maskValues && field === 'value' && !visible ? 'password' : 'text'}
                      autoComplete="off"
                      spellCheck={false}
                      aria-label={`${fields[field]} ${i + 1}`}
                      placeholder={fields[field]}
                      value={row[field]}
                      onChange={(e) => update({ [field]: e.target.value })}
                      className="h-9 rounded-none border-0 px-2 shadow-none focus-visible:ring-2 focus-visible:ring-inset md:text-[13px] dark:bg-transparent"
                    />
                  </TableCell>
                ))}
                <TableCell className="p-0 text-center">
                  {existing && (
                    <IconButton
                      icon={X}
                      label={`Remove ${row.key || 'row'} ${i + 1}`}
                      onClick={() => onChange(rows.filter((_, j) => i !== j))}
                    />
                  )}
                </TableCell>
              </TableRow>
            );
          })}
        </TableBody>
      </Table>
    </div>
  );
}
