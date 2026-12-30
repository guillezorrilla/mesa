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
            onChange={(e) => data.setFormat(e.target.value === 'csv' ? 'csv' : 'json')}
          >
            <option value="csv">CSV</option>
            <option value="json">JSON</option>
          </NativeSelect>
        </div>
      </div>
      <Textarea
        id="api-run-data"
        rows={8}
        spellCheck={false}
        autoComplete="off"
        className="max-h-72 bg-panel font-mono text-xs"
        value={data.text}
        onChange={(e) => data.setText(e.target.value)}
        placeholder={
          data.format === 'csv' ? 'ship,port\nKelp,West' : '[{"ship":"Kelp","port":"West"}]'
        }
      />
      <p className="text-xs text-muted-foreground">
        Use trusted data. Each row can change the destination URL and overrides matching variables
        for this run only. Leave blank to run once. Maximum 1,000 steps.
      </p>
    </div>
  );
}
