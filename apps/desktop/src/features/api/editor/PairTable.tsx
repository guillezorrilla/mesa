import type { ApiPair } from '@mesa/core/browser';
import { Eye, EyeOff, X } from 'lucide-react';
import { type ReactNode, useId, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';
import { UploadField } from './body/UploadField';
import type { Uploads } from './body/useUploads';
import { VariableInput } from './variables/VariableInput';

type Row = ApiPair & { file?: boolean };
const blank: Row = { key: '', value: '', description: '', enabled: true };
const fields = { key: 'Key', value: 'Value', description: 'Description' };

export function PairTable({
  rows,
  onChange,
  headers = false,
  files,
  generated,
  maskValues = false,
}: {
  rows: Row[];
  onChange: (rows: Row[], file?: File, index?: number) => void;
  headers?: boolean;
  files?: Uploads['picks'];
  generated?: ReactNode;
  maskValues?: boolean;
}) {
  const [visible, setVisible] = useState(false);
  const columns = ['key', 'value', 'description'] as const;
  const id = useId();
  return (
    <div className="overflow-hidden rounded-lg border">
      {headers && (
        <>
          <datalist id={`${id}names`}>
            {[
              'Accept',
              'Authorization',
              'Cache-Control',
              'Content-Type',
              'Content-Encoding',
              'If-None-Match',
              'User-Agent',
              'Origin',
              'X-Request-ID',
            ].map((name) => (
              <option key={name} value={name} />
            ))}
          </datalist>
          <datalist id={`${id}types`}>
            {[
              'application/json',
              'application/vnd.api+json',
              'text/plain',
              'text/html',
              'application/xml',
              'multipart/form-data',
              'application/x-www-form-urlencoded',
            ].map((type) => (
              <option key={type} value={type} />
            ))}
          </datalist>
        </>
      )}
      <Table className="table-fixed text-[13px]">
        <TableHeader className="bg-panel">
          <TableRow>
            <TableHead className="w-9">
              <span className="sr-only">Enabled</span>
            </TableHead>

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
          {generated}
          {[...rows, blank].map((row, i) => {
            const update = (patch: Partial<Row>, file?: File) => {
              const next = rows.slice();
              next[i] = { ...row, ...patch };
              onChange(next, file, file ? i : undefined);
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
                <TableCell className="p-0 text-center">
                  {existing && (
                    <Checkbox
                      aria-label={`Enable ${row.key || 'row'} ${i + 1}`}
                      checked={row.enabled}
                      onCheckedChange={(checked) => update({ enabled: checked === true })}
                    />
                  )}
                </TableCell>

                {columns.map((field) => {
                  const common = {
                    'aria-label': `${fields[field]} ${i + 1}`,
                    placeholder: fields[field],
                    value: row[field],
                    onChange: (e: { target: { value: string } }) =>
                      update({ [field]: e.target.value }),
                    className:
                      'h-9 rounded-none border-0 px-2 shadow-none focus-visible:ring-2 focus-visible:ring-inset md:text-[13px] dark:bg-transparent',
                  };
                  return (
                    <TableCell key={field} className="p-0 [&+td:not(:last-child)]:border-l">
                      {files && field === 'key' && (
                        <NativeSelect
                          size="sm"
                          aria-label={`Field type ${i + 1}`}
                          value={row.file ? 'file' : 'text'}
                          onChange={(e) => update({ file: e.target.value === 'file', value: '' })}
                        >
                          <option value="text">Text</option>
                          <option value="file">File</option>
                        </NativeSelect>
                      )}
                      {files && field === 'value' && row.file ? (
                        <div className="p-2">
                          <UploadField
                            label={`File ${i + 1}`}
                            disabled={!row.enabled}
                            name={row.value}
                            file={files.find((pick) => pick.index === i)?.file}
                            choose={(file) => update({ value: file.name }, file)}
                          />
                        </div>
                      ) : maskValues || field === 'description' ? (
                        <Input
                          {...common}
                          type={maskValues && field === 'value' && !visible ? 'password' : 'text'}
                          autoComplete="off"
                          spellCheck={false}
                        />
                      ) : (
                        <VariableInput
                          {...common}
                          list={
                            !headers
                              ? undefined
                              : field === 'key'
                                ? `${id}names`
                                : /^(content-type|accept)$/i.test(row.key)
                                  ? `${id}types`
                                  : undefined
                          }
                        />
                      )}
                    </TableCell>
                  );
                })}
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
