import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { UploadField } from '../editor/body/UploadField';
import type { Dataset } from './useDataset';

export function RunDataPanel({ data }: { data: Dataset }) {
  return (
    <div className="grid gap-2">
      <div className="flex flex-wrap items-center gap-3">
        <Label htmlFor="api-run-data" className="mr-auto font-medium">
          Dataset (optional)
        </Label>
        <UploadField
          label="Dataset file"
          file={data.file}
          choose={(file) => void data.load(file)}
        />
        <div className="w-24">
          <NativeSelect
            aria-label="Dataset format"
            size="sm"
            value={data.format}
            onChange={(e) => data.setFormat(e.target.value as typeof data.format)}
          >
            <option value="csv">CSV</option>
            <option value="json">JSON</option>
            <option value="ndjson">NDJSON</option>
            {data.format === 'xlsx' && <option value="xlsx">Excel</option>}
          </NativeSelect>
        </div>
      </div>
      {data.format === 'xlsx' ? (
        <p id="api-run-data" className="rounded-md border bg-panel p-3">
          Rows come from the first sheet of this workbook. Its first row names the columns.
        </p>
      ) : (
        <Textarea
          id="api-run-data"
          rows={8}
          spellCheck={false}
          autoComplete="off"
          className="max-h-72 bg-panel font-mono text-xs"
          value={data.text}
          onChange={(e) => data.setText(e.target.value)}
          placeholder={
            {
              csv: 'ship,port\nKelp,West',
              json: '[{"ship":"Kelp","port":"West"}]',
              ndjson: '{"ship":"Kelp","port":"West"}',
            }[data.format]
          }
        />
      )}
      <p className="text-xs text-muted-foreground">
        Use trusted data. Each row can change the destination URL and overrides matching variables
        for this run only. Leave blank to run once. Maximum 1,000 steps.
      </p>
    </div>
  );
}
